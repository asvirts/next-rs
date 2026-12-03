# Shared data cache for a Rust function on Vercel

For [Shared data cache for a Rust function on Vercel](https://github.com/asvirts/next-rs/issues/30). This branch is throwaway and is never merged.

Background: [Caching, SSG and PPR model](https://github.com/asvirts/next-rs/issues/26) left the Vercel DataCache slot as a provisional per-instance in-memory cache. [Verify ISR and cache tags with a Rust function on Vercel](https://github.com/asvirts/next-rs/issues/15) found that an `executable` function serves one request per instance, so an in-memory cache rarely hits.

Researched 2026-12-02 from source code and docs only. Nothing was deployed and no accounts were created.

## Short answer

Yes, a Rust `executable` function can reach Vercel Runtime Cache. Runtime Cache is a plain HTTPS key-value API. Vercel tells each function invocation where it is and how to authenticate through `x-vercel-sc-*` **request headers**, and `vercel_runtime` passes those headers to the handler untouched. Vercel's own Python runtime and Vercel Labs' Swift runtime, which ships as an `executable` function like ours, both build their Runtime Cache client from these headers. The protocol is small: GET, POST and DELETE on `/v1/suspense-cache/{key}`, plus `POST /v1/suspense-cache/revalidate?tags=…`. It has TTLs and tags. It isn't documented as a public protocol, but three first-party clients in three languages implement it byte-for-byte the same way.

Upstash Redis from the Vercel Marketplace is the fallback, reached over its REST API, with a tag-version scheme for tags.

## Sources

Primary sources only:

- **`@vercel/functions` 3.12.1** (npm, published 2026-12-03 UTC), files `cache/index.js` and `cache/build-client.js`. Source: [`packages/functions/src/cache`](https://github.com/vercel/vercel/tree/main/packages/functions/src/cache).
- **Vercel Python runtime**, [`python/vercel-runtime/src/vercel_runtime/cache.py`](https://github.com/vercel/vercel/blob/main/python/vercel-runtime/src/vercel_runtime/cache.py) and [`vc_init.py`](https://github.com/vercel/vercel/blob/main/python/vercel-runtime/src/vercel_runtime/vc_init.py).
- **`vercel` Python SDK**, [`src/vercel-cache/vercel/cache/`](https://github.com/vercel/vercel-py/tree/main/src/vercel-cache/vercel/cache): `runtime_cache.py`, `cache_build.py` and `context.py`.
- **Vercel Labs Swift runtime** ([vercel-labs/swift-vercel-runtime](https://github.com/vercel-labs/swift-vercel-runtime)): `Sources/VercelRuntime/RuntimeCacheConfiguration.swift`, `Sources/VercelCache/RuntimeCacheService.swift` and the README.
- **`vercel dev`'s local Runtime Cache**, [`packages/cli/src/util/dev/runtime-cache.ts`](https://github.com/vercel/vercel/blob/main/packages/cli/src/util/dev/runtime-cache.ts).
- **`vercel_runtime` 2.4.1** (crates.io), `src/lib.rs`.
- **Vercel docs** (fetched as Markdown):
  - [Runtime Cache](https://vercel.com/docs/runtime-cache) (last updated 2026-08-28)
  - [`@vercel/functions` reference](https://vercel.com/docs/functions/functions-api-reference/vercel-functions-package#getcache)
  - [Purging CDN cache](https://vercel.com/docs/caching/cdn-cache/purge)
  - [REST `invalidate-by-tags`](https://vercel.com/docs/rest-api/edge-cache/invalidate-by-tag)
  - [Redis on Vercel](https://vercel.com/docs/redis)
- **Upstash docs**:
  - [REST API](https://upstash.com/docs/redis/features/restapi)
  - [Pricing](https://upstash.com/docs/redis/overall/pricing)
  - [Max request size](https://upstash.com/docs/redis/troubleshooting/max_request_size_exceeded)
  - [Vercel integration](https://upstash.com/docs/redis/howto/vercelintegration)
- **`@upstash/redis` 1.41.1** (npm), `nodejs.js`.

## 1. How a function reaches Runtime Cache

### Where the endpoint and credentials come from

`getCache()` in `@vercel/functions` picks a backend on every call, in this order (`cache/index.js`):

1. `globalThis[Symbol.for("@vercel/request-context")].get().cache`: a client the Node runtime puts in the request context.
2. A `BuildCache` HTTP client built from the env vars `RUNTIME_CACHE_ENDPOINT` (a URL prefix) and `RUNTIME_CACHE_HEADERS` (a JSON object of headers to send). `vercel dev` sets these to point at its local store (`runtime-cache.ts`), and builds use them too.
3. An in-process `InMemoryCache`, with a one-time "Runtime Cache unavailable" warning.

Inside a deployed function, the endpoint arrives **per request, as headers**. Vercel's Python runtime (`vercel_runtime/cache.py`) reads them from each incoming request:

| Request header | Meaning |
| --- | --- |
| `x-vercel-sc-host` | Cache host. Required. |
| `x-vercel-sc-basepath` | Path prefix, default `""`. |
| `x-vercel-sc-protocol` | Default `https`. |
| `x-vercel-sc-headers` | JSON object of headers to send with every cache request. These carry the credentials. |
| `x-vercel-sc-no-header-leak` | Set when the proxy wants these headers hidden from app code. |
| `x-vercel-sc-runtime-cache` | Always stripped by the Python runtime. Its meaning isn't documented. |

From those it builds the endpoint `{protocol}://{host}{basepath}/v1/suspense-cache/`. It sends the `x-vercel-sc-headers` values plus `x-vercel-internal-sc-client-origin: RUNTIME_CACHE` and `x-vercel-internal-sc-client-name: RUNTIME_CACHE`, which tell the service to use Runtime Cache. It installs that client into the request context for the length of the request and clears it afterwards (`vc_init.py`, around the `handler-started` and `end` IPC messages).

The Swift runtime does the same: `RuntimeCacheConfiguration.swift` says *"Vercel passes it to every request as `x-vercel-sc-*` headers"*. Its README states that the binary runs on *"Vercel's `executable` runtime … directly"* and that Runtime Cache is *"shared by every instance of your function in a region … keys are hashed the same way as in Node, so Swift and Node functions using the same keys and namespace share entries"*.

### What `vercel_runtime` does with these headers

`vercel_runtime` 2.4.1 (`src/lib.rs`) reads only `x-vercel-internal-invocation-id` and `x-vercel-internal-request-id` for its IPC log context. It hands the rest of the `hyper` request to the service unchanged. So a next.rs handler sees `x-vercel-sc-*` the same way the Swift and Python runtimes do. It has to strip them itself before user code sees the request, as the Python and Swift runtimes do.

Not verified: no `executable` deployment was inspected for these headers, because the [ISR probe](https://github.com/asvirts/next-rs/blob/research/vercel-isr-probe/docs/research/vercel-isr-probe.md) didn't dump request headers. The Swift runtime is a first-party `executable` deployment that depends on them, which is strong evidence that they arrive. A one-route probe that reports which `x-vercel-sc-*` headers are present (names only, never values) would settle it.

### The protocol

It's the same in `build-client.js` (Node), `cache_build.py` (Python) and `RuntimeCacheService.swift` (Swift):

| Operation | Request | Response |
| --- | --- | --- |
| get | `GET {endpoint}{key}` | `404` is a miss. `200` with `x-vercel-cache-state: fresh` has the value as a JSON body. Any other state (`stale`, `expired`) is treated as a miss and the body is discarded. |
| set | `POST {endpoint}{key}`, JSON body. Optional headers: `x-vercel-revalidate: <ttl seconds>`, `x-vercel-cache-tags: a,b`, `x-vercel-cache-item-name: <label for observability>` | `200` |
| delete | `DELETE {endpoint}{key}` | `200` |
| expire tags | `POST {endpoint}revalidate?tags=a,b` | `200` |

- **Keys:** clients hash keys before sending them. The default is a djb2 variant (`hash * 33 ^ c`, printed as unsigned hex), optionally prefixed `namespace$`. A Rust client may use any key, but matching the hash lets it share entries with Node.
- **Values:** values are JSON. The server doesn't seem to parse them, but every client sends JSON, so a Rust client should too, for example serde values or a JSON string wrapping the next.rs serialization.
- **Timeouts:** the Node and Swift clients time out after 500 ms, adjustable with `RUNTIME_CACHE_TIMEOUT`. Node and Python swallow errors and return a miss. Swift throws.
- **Stale reads:** a `200` with `x-vercel-cache-state: stale` suggests the service returns the stale body after a tag expiry, but every first-party client throws it away. Serving it stale-while-revalidating is possible in principle, but nothing documents it.

### Is it stable enough to call from Rust?

The wire protocol is not in Vercel's public docs, but it's effectively fixed:

- Vercel ships it in three first-party clients, Node, Python and Swift. The Swift one was written in October 2026 to match Node byte-for-byte, down to path encoding and TTL formatting.
- `vercel dev` serves the same `/v1/suspense-cache/` API locally.
- Next.js's Data Cache is being moved onto the same service (see "Data cache is unifying with Runtime Cache" in the [Runtime Cache docs](https://vercel.com/docs/runtime-cache)).

The risk is that Vercel changes the headers. Mitigations: keep the client in the Vercel adapter, keep it tiny, and fall back to a per-instance cache with a logged warning if the headers are missing, like every first-party client does.

### Limits ([Runtime Cache docs](https://vercel.com/docs/runtime-cache#limits-and-usage))

| Property | Value |
| --- | --- |
| Item size | 2 MB. "Items larger than this will not be cached." |
| Tags per item | 128 |
| Tag length | 256 bytes, with no commas (comma is the separator) |
| TTL | Set per entry (`x-vercel-revalidate`). Entries can also be evicted early. |
| Scope | Regional: each region has its own cache. Split by environment (`production` and `preview`). Per project on Pro and Enterprise. **On Hobby, one cache is shared by all projects in the team**, including its storage limit and LRU eviction. |
| Durability | Ephemeral: fixed storage limit per cache, LRU eviction. |
| Across deployments | Kept. Storage is keyed by owner, project, environment and key, with no deployment component. Whether a new build can still read an entry depends on the key it writes. |
| Tag expiry propagation | `expireTag` "is propagated globally across all Vercel regions within 300ms". |
| Revalidation rate limit | Hobby 50/s per team, Pro 200/s per team, Enterprise 500/s per project, averaged over 30 s. `expireTag` over the limit **resolves as if it had succeeded**, so batch several tags into one call. |

## 2. Tags and how purges reach Runtime Cache

- **Tags on Runtime Cache entries:** yes. They're set with `x-vercel-cache-tags` on write and expired with `POST revalidate?tags=`. In `vercel dev`'s reference store, an expired tag makes entries written before the expiry miss, while entries written after it are fresh (`runtime-cache.ts`, `expireTags` and `isStale`).
- **`expireTag` doesn't reach ISR.** The `@vercel/functions` reference says: *"Runtime Cache entry tags will not apply to ISR pages, so you cannot use expireTag to invalidate both caches."*
- **A tag purge does reach Runtime Cache.** The [purge docs](https://vercel.com/docs/caching/cdn-cache/purge) say: *"When you purge by cache tag, Vercel purges all three types of cache: CDN cache, Runtime Cache, and Data Cache."* That covers `invalidateByTag`/`dangerouslyDeleteByTag`, the CLI, the dashboard and REST `POST /v1/edge-cache/invalidate-by-tags`. The Runtime Cache page adds: *"use the same cache tag for both to manage them together."*
- **The docs disagree on Next.js.** The `@vercel/functions` reference still says *"Next.js's `revalidatePath` and `revalidateTag` APIs do not invalidate the Runtime Cache"*, while the Runtime Cache page lists them under the same revalidation rate limit. next.rs doesn't use `next/cache`, so this doesn't matter here, but it shows that the cross-layer behaviour is still moving. **Whether a REST tag purge expires a Runtime Cache entry has not been tested.**
- **`invalidateByTag` from non-Node runtimes:** in `@vercel/functions` it calls `getContext().purge`, an object the Node runtime provides. Neither the Python runtime nor the Swift runtime provides an equivalent purge hook. For a Rust function, a CDN or ISR tag purge is still the REST call with a token from the environment, as the ISR probe found.

## 3. Fallback: Upstash Redis from the Marketplace

Vercel KV is gone. Existing stores moved to Upstash in December 2024, and new projects install a Redis integration from the Marketplace ([Redis on Vercel](https://vercel.com/docs/redis)). The integration adds the credentials to the project as environment variables. `@upstash/redis` 1.41.1 `Redis.fromEnv()` reads `UPSTASH_REDIS_REST_URL`/`UPSTASH_REDIS_REST_TOKEN` or, as Vercel KV did, `KV_REST_API_URL`/`KV_REST_API_TOKEN`.

- **Access from Rust:** the [REST API](https://upstash.com/docs/redis/features/restapi) is HTTPS with `Authorization: Bearer <token>`, and commands are path segments (`/set/foo/bar/EX/100`) or a JSON array in the body. Pipelines and transactions exist, so a Rust client is a thin layer over `reqwest`/`hyper`. A TCP Redis client also works from a function, but each new instance would open a new connection.
- **Latency:** Upstash doesn't publish a figure in the pages read. It's one HTTPS round trip to the database's region, so the database should be placed in the function's region (`iad1` by default). The [Global Database](https://upstash.com/docs/redis/features/globaldatabase) adds read replicas. **Not measured.**
- **Limits and pricing** ([Upstash pricing](https://upstash.com/docs/redis/overall/pricing)):
  - Free: 1 database, 250 MB, 500K commands/month, 10 MB max request.
  - Pay as you go: $0.20 per 100K commands, 10 MB max request, 100 MB max record.
  - Fixed plans: from $10/month for 250 MB.
- **Tags: a tag-version scheme**, the same idea as the Workers KV one, with no tag index to maintain:
  - Each tag `t` has a counter `tag:{t}`. An entry stores its value plus the counter values of its tags at write time.
  - A read fetches the entry and its tags' current counters in one pipelined round trip (`GET` + `MGET`). It's a hit only if every counter still matches.
  - `revalidate_tag(t)` is `INCR tag:{t}`. That's one command, and a stale entry is still readable for stale-while-revalidate.
  - The TTL is set with `EX` on write. Counters never expire, or carry a long TTL.

## 4. Pricing and plan limits that matter

| | Runtime Cache ([pricing](https://vercel.com/docs/runtime-cache#pricing)) | Upstash Redis |
| --- | --- | --- |
| Unit | 8 KB read unit or 8 KB write unit, priced by region | 1 command |
| Hobby, free | 1M read units and 200K write units per month across the team. **Over the allotment, Runtime Cache is paused** for the rest of the period (up to 30 days), with no charge. | Free plan: 500K commands/month, 250 MB |
| Pro | Uses the monthly credit, then $0.40–0.64 per 1M read units and $4.00–6.40 per 1M write units | Pay as you go: $0.20 per 100K commands |
| Other | Hobby: one cache shared by all projects in the team. Revalidation limits of 50/s (Hobby) and 200/s (Pro). | Billed by Upstash through the Marketplace, as a separate integration the user installs |

What this means for next.rs:

- Writes cost about 10× reads, so large PPR shells that are rewritten often are the expensive case.
- On Hobby, a paused cache returns errors or misses. The client must treat any failure as a miss, as all first-party clients do.

## What this means for next.rs

- **Default the Vercel DataCache to Runtime Cache:**
  - **Client:** a small HTTP client in the Vercel adapter, configured per request from `x-vercel-sc-*`. It strips those headers before user code sees the request.
  - **Local and build:** use `RUNTIME_CACHE_ENDPOINT`/`RUNTIME_CACHE_HEADERS`. This also works under `vercel dev`.
  - **Missing configuration:** fall back to the per-instance in-memory cache with one warning.
  - **Errors and timeouts:** treat them as misses, with a 500 ms timeout like Node.
- **`#[cache]` entries map directly:**
  - The serialized value goes in a JSON body, `revalidate` maps to `x-vercel-revalidate`, and tags map to `x-vercel-cache-tags`.
  - Stale-while-revalidate on `revalidate` expiry has to come from the framework (store `written_at`, serve the stale value, refresh in `waitUntil`). Runtime Cache's TTL is an expiry.
  - Key: namespace plus hash of the cache function's identity and arguments. Entries survive deploys, so either put a build or schema hash in the key, or make a failed deserialize a miss. On Hobby, the namespace also has to keep projects apart.
- **PPR shells:**
  - Shells fit if they're under 2 MB. Larger ones are skipped (not cached), not errors.
  - Shells keep the regional scope. That's fine because a function runs in one region by default.
- **`next::revalidate_tag` on Vercel:**
  - Call Runtime Cache `POST revalidate?tags=` for DataCache entries. It needs no extra token.
  - Call REST `invalidate-by-tags` for ISR and CDN entries. It needs a token, as the ISR probe found.
  - Batch tags into one call per layer to stay under the rate limit, which `expireTag` doesn't report.
  - Once a probe confirms that the REST purge alone also expires Runtime Cache entries, the first call becomes optional.
- **Fallback, opt-in:** Upstash Redis over REST with the tag-version scheme above, for apps that need a cache that isn't regional and isn't evicted, or that run where Runtime Cache isn't available.

## Open questions for a probe (not done here)

1. **Header presence:** does a BOA `executable` function receive `x-vercel-sc-host` and `x-vercel-sc-headers`? Log the names only.
2. **Round trip:** a GET/POST round trip to Runtime Cache from `iad1`, and its latency.
3. **REST purge:** does REST `invalidate-by-tags` expire a Runtime Cache entry with the same tag?
4. **Stale state:** after `expireTag`, does a GET return `200` with `x-vercel-cache-state: stale` and the old body?
5. **Upstash latency:** REST latency from the same region.
