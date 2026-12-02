# Vercel deploy options for a Rust framework

Research for [asvirts/next-rs#3](https://github.com/asvirts/next-rs/issues/3). State as of 2026-12-02. Sources are Vercel's docs (fetched as Markdown on that date), the `vercel/vercel` monorepo at commit [`155eacf`](https://github.com/vercel/vercel/tree/155eacfa16840e68ae54bc50ee72fc8e16733857) (2026-11-12), and the `vercel_runtime` 2.4.1 crate source. Claims marked **(source only)** come from code and are not in the public docs. Claims marked **(unverified)** need a throwaway deploy to confirm.

## TL;DR

- **Rust is an official Vercel runtime (Beta) and runs on Fluid compute.** It has two modes. (a) The binary links the `vercel_runtime` crate (v2, `tokio` + `hyper` 1) and speaks Vercel's IPC protocol. (b) Since `@vercel/rust` 1.5.0 there is a "standalone" mode: any plain HTTP server listening on `$PORT`, with a Vercel-supplied Go IPC proxy in front of it. Both modes ship as a function with `runtime: "executable"` and `supportsResponseStreaming: true`. The community `vercel-community/rust` runtime is deprecated and archived (Jan 2026).
- **Recommended adapter shape: `cargo next build` writes Build Output API v3 (`.vercel/output`) directly.** The output is one Rust "executable" function for all dynamic routes, `static/` for `public/` and the island bundles, and prerender functions for SSG/ISR. The zero-config `@vercel/rust` builder only emits one function plus a catch-all route, so it cannot express prerender/ISR. A BOA adapter is the only way to get SSG/ISR on Vercel from Rust.
- **Streaming: yes.** Response streaming is on for both Rust modes, and streamed responses escape the 4.5 MB response limit. Gotcha: `vercel_runtime`'s Axum `VercelLayer` buffers any response whose content type is not `text/event-stream` or `application/json`, so it would buffer streamed HTML. The adapter must call `vercel_runtime::run` with its own service, not go through `VercelLayer`.
- **Prerender/ISR: available through BOA prerender functions**, which work with any function runtime as far as the docs and code show (an executable runtime is **unverified**). They cover `expiration` (time-based), `bypassToken` (Draft Mode, plus on-demand revalidation via `x-prerender-revalidate`), `fallback`, `allowQuery`, and so on. Tag-based revalidation exists via the `Vercel-Cache-Tag` response header plus purge (`@vercel/functions`, CLI, or REST `POST /v1/edge-cache/invalidate-by-tags`). The in-function APIs (`addCacheTag`, `invalidateByTag`, `getCache`) are injected by the Node/Python bridge only, so Rust must call the REST API with a token. Whether a tag header on a *prerender* response is honoured is **unverified**. PPR uses an undocumented prerender `chain` field that only Next.js uses.
- **Static assets:** `.vercel/output/static/` is served from the CDN, cannot be cache-bypassed, and is skew-scoped per deployment. Content-hashed island JS/WASM/CSS can go in `static/_vercel/immutable/` with an `immutable.json` manifest so they stay valid across deployments. `public/` copies straight into `static/`.
- **Limits:** 250 MB uncompressed per function, 2 GB/1 vCPU default memory (4 GB on Pro), 300 s default and 800 s max duration (Pro), 4.5 MB request body for Rust, 1,024 file descriptors per instance, read-only filesystem with 500 MB `/tmp`. There are no Rust-specific cold-start numbers. Fluid pre-warms production functions, and archived functions (idle 2 weeks prod / 3 days preview) add ≥1 s to the first start.
- **Cache primitives available to Rust:** CDN caching via `Cache-Control` / `CDN-Cache-Control` / `Vercel-CDN-Cache-Control` headers, `Vercel-Cache-Tag`, and ISR prerenders. **Runtime Cache is not reachable from Rust**: there is no public HTTP API, and `@vercel/functions` gets it from a request context that only the JS/Python bridges inject. Routing Middleware also cannot be Rust (Node/Bun/Python, or Edge in BOA).
- **Constraints on the core (`tower::Service` + `Platform`):**
  1. The Vercel adapter needs tokio, because `vercel_runtime::run` requires `S: tower::Service<(AppState, hyper::Request<Incoming>)> + Send + Clone + 'static` with `S::Future: Send`. So the core's server futures must be `Send` for this target, and response bodies must be `Send + Sync + 'static` (`BoxBody`) or be pumped through a channel.
  2. `Platform` needs a `wait_until`/background-task hook, because work after the response is only kept alive if it is registered (`AppState::wait_until`, which delays the IPC `end` message).
  3. The `Platform` cache store cannot assume a shared platform KV on Vercel. Its options are per-instance memory, CDN headers/tags, or an external store.
  4. Middleware runs inside the function, so it does **not** run for static files or CDN/ISR cache hits.
  5. One long-lived process serves concurrent requests (Fluid), so per-request state must not be global.
- **Edge (WASM in a V8 Edge Function) is not a viable primary target.** Its code limit is 1/2/4 MB gzipped, it needs a JS entrypoint, Vercel "recommend[s] migrating from edge to Node.js", and Next.js 16.3 dropped `runtime = 'edge'`.

## The options

### 1. Official Rust runtime, `vercel_runtime` mode

- Docs: "The Rust runtime is available in Beta on all plans ... runs on Fluid compute". Handlers live in `api/*.rs`, each declared as a `[[bin]]`. The example uses `tokio` + `vercel_runtime = "2"` and `run(service_fn(handler))`. A Rust Axum template is linked. ([Rust runtime docs](https://vercel.com/docs/functions/runtimes/rust))
- The runtimes table describes Rust as taking "an entrypoint of a Rust function using the `vercel_runtime` crate". ([Runtimes](https://vercel.com/docs/functions/runtimes))
- Fluid compute lists Rust among its supported runtimes. "Optimized concurrency" (many invocations per instance) is documented for Node.js and Python only. ([Fluid compute](https://vercel.com/docs/fluid-compute))
- Crate: `vercel_runtime` 2.4.1 (2026-09-22). 2.0.0 shipped 2025-12-02. Its repository is `vercel/vercel`. ([crates.io API](https://crates.io/api/v1/crates/vercel_runtime))
- **How it works (source only)** ([`lib.rs` 2.4.1](https://docs.rs/crate/vercel_runtime/2.4.1/source/src/lib.rs)):
  - `run<S>(service: S)` requires `S: tower::Service<(AppState, hyper::Request<hyper::body::Incoming>), Response = Response<ResponseBody>, Error = Error> + Send + Clone + 'static`, with `S::Future: Send + 'static`.
  - It binds an HTTP/1.1 `hyper` server on `127.0.0.1:$VERCEL_DEV_PORT` (default 3000) with `tokio`. It connects to the Unix socket at `VERCEL_IPC_PATH` and sends `{"type":"server-started","payload":{"initDuration","httpPort"}}`.
  - Each request carries `x-vercel-internal-invocation-id` / `x-vercel-internal-request-id`. After the response, plus any `wait_until` work, it sends an `{"type":"end", ...}` IPC message. It answers `/_vercel/ping` with 200, enables HTTP upgrades (WebSockets), and drains `waitUntil` work on `SIGTERM`.
  - `ResponseBody` wraps `http_body_util::combinators::BoxBody<Bytes, Box<dyn Error + Send + Sync>>`. Its `From<StreamBody<T>>` requires `T: Stream + Send + Sync + 'static`. ([`types.rs`](https://docs.rs/crate/vercel_runtime/2.4.1/source/src/types.rs))
  - `AppState::wait_until(fut)` registers background work "bounded by the function's `maxDuration`". `LogContext` sends request-scoped logs over IPC.
  - Dependencies: `tokio` (full), `hyper` 1, `tower` 0.5, and optionally `axum` 0.8 and `actix-web` 4. ([Cargo.toml](https://docs.rs/crate/vercel_runtime/2.4.1/source/Cargo.toml.orig))
  - **Axum gotcha:** `VercelService` collects the whole request body into memory. `StreamingUtils::process_response` streams only when `content-type` contains `text/event-stream` or `application/json`, and otherwise calls `axum::body::to_bytes` on the whole body. ([`axum/mod.rs`](https://docs.rs/crate/vercel_runtime/2.4.1/source/src/axum/mod.rs))
- **Builder output (source only):** `@vercel/rust` compiles with `cargo build --release` (or `cargo zigbuild --target x86_64|aarch64-unknown-linux-gnu` for prebuilt deploys from macOS/Linux; Windows prebuilt is unsupported). It emits a `Lambda` with `handler: "executable"`, `runtime: "executable"`, `runtimeLanguage: "rust"`, `supportsResponseStreaming: true`, and architecture `x86_64` (default) or `arm64`. It installs Rust on the build image via `rustup` if missing. ([`packages/rust/src/index.ts`](https://github.com/vercel/vercel/blob/155eacfa16840e68ae54bc50ee72fc8e16733857/packages/rust/src/index.ts), [`compile.ts`](https://github.com/vercel/vercel/blob/155eacfa16840e68ae54bc50ee72fc8e16733857/packages/rust/src/lib/compile.ts), [`rust-toolchain.ts`](https://github.com/vercel/vercel/blob/155eacfa16840e68ae54bc50ee72fc8e16733857/packages/rust/src/lib/rust-toolchain.ts))

### 2. Official Rust runtime, standalone server mode

- Changelog `@vercel/rust` 1.5.0: "Add standalone server mode for Rust, matching the Go framework preset. A project that is not an `api/**` handler and does not depend on the `vercel_runtime` crate now deploys as a plain HTTP server listening on `$PORT`, adapted to the executable runtime by the shared IPC proxy ... `waitUntil` and request-scoped logs still require `vercel_runtime`." Version 3.0.1 marked the Rust framework preset stable. ([CHANGELOG](https://github.com/vercel/vercel/blob/155eacfa16840e68ae54bc50ee72fc8e16733857/packages/rust/CHANGELOG.md))
- Framework presets: `rust` (detected by `Cargo.toml` + `src/main.rs`, with `getOutputDirName: 'public'`) and `axum` (experimental, detected by `axum =` in `Cargo.toml`). ([frameworks.ts](https://github.com/vercel/vercel/blob/155eacfa16840e68ae54bc50ee72fc8e16733857/packages/frameworks/src/frameworks.ts))
- **Output (source only):** the function holds two files, `executable` (Vercel's prebuilt Go proxy) and `user-server` (your binary). Routes are `{handle: "filesystem"}` and then `/(.*)` → `/rust` with a `request.path` transform. The filesystem phase therefore serves `public/` before the server sees the request. ([`standalone-server.ts`](https://github.com/vercel/vercel/blob/155eacfa16840e68ae54bc50ee72fc8e16733857/packages/rust/src/standalone-server.ts), [`ipc-proxy/src/index.ts`](https://github.com/vercel/vercel/blob/155eacfa16840e68ae54bc50ee72fc8e16733857/internals/ipc-proxy/src/index.ts))
- **Proxy behaviour (source only):** it spawns `user-server` with `PORT=<internal>` and polls TCP every 50 ms (30 s timeout). It strips `x-vercel-internal-*` headers, reverse-proxies the request (streaming and upgrades supported), and sends `end` when the response finishes. ([`proxy.go`](https://github.com/vercel/vercel/blob/155eacfa16840e68ae54bc50ee72fc8e16733857/internals/ipc-proxy/bootstrap/proxy.go), [`utils.go`](https://github.com/vercel/vercel/blob/155eacfa16840e68ae54bc50ee72fc8e16733857/internals/ipc-proxy/bootstrap/utils.go))
- **Fit for next.rs:** it is attractive because the self-host binary (hyper/tokio) would deploy unchanged. But it has no `waitUntil`, adds an extra proxy hop and a cold-start poll, and the proxy binary ships inside Vercel's builder (`@vercel-internals/ipc-proxy` is an internal workspace package). That makes it reachable only through the zero-config builder, not a framework-written BOA. It also gives no prerender/ISR.

### 3. Build Output API v3 with a custom (Rust executable) function

This is the option the next.rs adapter should target.

- **Layout** ([Primitives](https://vercel.com/docs/build-output-api/primitives)):
  - `.vercel/output/config.json`: `version: 3`, `routes`, `overrides`, `framework`, `crons`, `afterCacheBypass`, and so on. ([Configuration](https://vercel.com/docs/build-output-api/configuration))
  - `.vercel/output/static/`: public files served by the CDN at `/`, unmodified.
  - `.vercel/output/functions/<path>.func/` with a `.vc-config.json`. A `.func` can be a symlink to another `.func`, so many routes can share one binary.
  - `.vercel/output/functions/<path>.prerender-config.json` plus an optional `<path>.prerender-fallback.<ext>` for ISR.
- **`.vc-config.json` base config:** `runtime` and `handler` are required. Optional fields: `memory`, `architecture` (`x86_64`/`arm64`), `maxDuration`, `environment`, `regions`, `supportsWrapper`, and `supportsResponseStreaming`. The docs only list Node.js and Edge examples for `runtime`. ([Primitives](https://vercel.com/docs/build-output-api/primitives))
- **The `executable` runtime in BOA (source only):** `vercel build` serializes each `Lambda` into `.vc-config.json` by spreading its fields (`{...lambda, handler, maxConcurrency, ...}`). The Rust builder's output therefore lands in `.vercel/output` as `{"runtime":"executable","handler":"executable","runtimeLanguage":"rust","supportsResponseStreaming":true,"architecture":"x86_64",...}`, and that is what `vercel deploy --prebuilt` uploads. ([`write-build-result.ts`](https://github.com/vercel/vercel/blob/155eacfa16840e68ae54bc50ee72fc8e16733857/internals/builder-orchestration/src/write-build-result.ts), [`lambda.ts`](https://github.com/vercel/vercel/blob/155eacfa16840e68ae54bc50ee72fc8e16733857/packages/build-utils/src/lambda.ts)) A framework writing the same files gets the same deployment. The risk is that `"executable"`, the IPC protocol and `runtimeLanguage` are undocumented. Using the `vercel_runtime` crate keeps the protocol Vercel's responsibility.
- `Lambda` also has a `maxConcurrency` field (1–8192, "Maximum number of requests that one function instance can process concurrently") **(source only)**. ([`max-concurrency.ts`](https://github.com/vercel/vercel/blob/155eacfa16840e68ae54bc50ee72fc8e16733857/packages/build-utils/src/max-concurrency.ts))
- **Routing:** BOA `routes` is the low-level route table. `@vercel/routing-utils#getTransformedRoutes` converts `vercel.json`-style redirects, rewrites and headers into it. ([Features](https://vercel.com/docs/build-output-api/features)) The limit is 2,048 routes per deployment. ([Limits](https://vercel.com/docs/limits))
- **Build:** a BOA can be produced locally and deployed with `--prebuilt`, or by a build command on Vercel. A custom build command must install Rust itself, since the builder's `rustup` step only runs inside `@vercel/rust`. The build step has a 45-minute cap, and the CLI source upload limit is 100 MB (Hobby) or 1 GB (Pro). ([Limits](https://vercel.com/docs/limits)) BOA `cache` globs (for example `target/**`) only apply when Vercel builds from source. ([Configuration](https://vercel.com/docs/build-output-api/configuration))

### 4. Edge (Rust compiled to WASM inside an Edge Function)

- Edge functions need a JS/TS entrypoint and can import `.wasm`. `WebAssembly.instantiate` only works on modules provided via `import`. ([Wasm](https://vercel.com/docs/functions/runtimes/wasm), [Primitives](https://vercel.com/docs/build-output-api/primitives))
- The code-size limit after gzip is 1 MB (Hobby), 2 MB (Pro) or 4 MB (Enterprise). A function must begin responding within 25 s and can stream for up to 300 s. The request body limit is 4.5 MB. ([Edge runtime](https://vercel.com/docs/functions/runtimes/edge), [Limits](https://vercel.com/docs/functions/limitations))
- "We recommend migrating from edge to Node.js for improved performance and reliability." "Starting in Next.js 16.3, setting `runtime = 'edge'` is no longer supported." ([Edge runtime](https://vercel.com/docs/functions/runtimes/edge))
- Edge's only unique role is BOA Routing Middleware (`middlewarePath` points at an Edge function). ([Features](https://vercel.com/docs/build-output-api/features)) That is the only way to run code *before* the CDN cache on Vercel without Node, Bun or Python. Not recommended for v0.1.

### 5. Container runtime (for completeness)

- Beta. A root `Dockerfile` runs an HTTP server on `$PORT` (default 80) with the same function limits and Active CPU pricing. Instances scale in after 5 minutes idle (production) or 30 seconds (preview), with a 30 s `SIGTERM` grace period. ([Container runtime](https://vercel.com/docs/functions/runtimes/container)) It is a fallback for a self-host-style binary, but gives no prerender/ISR integration.

## Per-question details

### Response streaming
- Both Rust modes set `supportsResponseStreaming: true`. ([index.ts](https://github.com/vercel/vercel/blob/155eacfa16840e68ae54bc50ee72fc8e16733857/packages/rust/src/index.ts), [ipc-proxy](https://github.com/vercel/vercel/blob/155eacfa16840e68ae54bc50ee72fc8e16733857/internals/ipc-proxy/src/index.ts))
- In BOA it is the `supportsResponseStreaming` flag in `.vc-config.json`. ([Primitives](https://vercel.com/docs/build-output-api/primitives))
- "The response body size limit is 4.5 MB, except for streamed responses." Max duration includes streaming time. ([Limits](https://vercel.com/docs/functions/limitations))
- Avoid `vercel_runtime::axum::VercelLayer` for HTML streaming (see option 1).

### Prerendering, ISR and on-demand revalidation
- **Prerender config fields:** `expiration` (seconds or `false`), `group`, `bypassToken`, `fallback`, `allowQuery`, `passQuery`, `allowHeader`, `initialHeaders`, `initialStatus`, `exposeErrBody`, `sourcePath`. ([Primitives](https://vercel.com/docs/build-output-api/primitives))
- **Draft Mode:** set a `__prerender_bypass=<bypassToken>` cookie.
- **On-demand ISR:** send `GET`/`HEAD` with `x-prerender-revalidate: <bypassToken>`. ([Features](https://vercel.com/docs/build-output-api/features)) This revalidation is scoped to the domain and deployment it is sent to. Tag-based revalidation applies to every domain and deployment in the project and environment. ([ISR](https://vercel.com/docs/incremental-static-regeneration))
- **ISR lifecycle:** request collapsing, durable ISR storage, and stale content kept with a 30 s retry when revalidation fails. A failure is a network error, a status other than 200/301/302/307/308/404/410, or a function error. ([ISR](https://vercel.com/docs/incremental-static-regeneration))
- **`afterCacheBypass`:** up to three rules that re-invoke the prerender function based on request or cached-response headers. ([Configuration](https://vercel.com/docs/build-output-api/configuration))
- **Fields beyond the docs (source only):** `build-utils`' `Prerender` also has `staleExpiration`, `experimentalBypassFor`, `experimentalStreamingLambdaPath`, `chain {outputPath, headers}`, `partialFallback`, `initialMetadata.compute: 'static'|'resuming'|'blocking'` and `onMiss`. The Next.js builder uses `chain` for PPR: a prerendered static shell is served and then a function appends the dynamic part, with `x-matched-path` set. None of this is in the BOA docs. ([prerender.ts](https://github.com/vercel/vercel/blob/155eacfa16840e68ae54bc50ee72fc8e16733857/packages/build-utils/src/prerender.ts), [next utils.ts](https://github.com/vercel/vercel/blob/155eacfa16840e68ae54bc50ee72fc8e16733857/packages/next/src/utils.ts))
- **Tags:** cache tags come from the `Vercel-Cache-Tag` response header (comma-separated), `addCacheTag()`, or Next's `cacheTag()`. "Functions using ISR don't have access to the raw Response headers. You can add cache tags by importing addCacheTag." Purging a tag purges the CDN cache, Runtime Cache and Data Cache. Limits: 128 tags per response, 256 bytes per tag, 16 tags per REST call. Purge rate limits: 50/s (Hobby), 200/s (Pro), 500/s per project (Enterprise). ([Purge](https://vercel.com/docs/caching/cdn-cache/purge))
- **REST purge:** `POST /v1/edge-cache/invalidate-by-tags?projectIdOrName=...` with a bearer token. ([REST](https://vercel.com/docs/rest-api/edge-cache/invalidate-by-tag))
- **(unverified)** Whether a Rust prerender function's `Vercel-Cache-Tag` header tags the ISR entry, and whether a prerender's `.func` may use the `executable` runtime. Both need a throwaway deploy.

### Static assets and `public/`
- `.vercel/output/static/` is served by the CDN at `/`. "Vercel doesn't allow bypassing the cache for static files." ([Primitives](https://vercel.com/docs/build-output-api/primitives), [CDN cache](https://vercel.com/docs/caching/cdn-cache))
- **Immutable assets:** content-addressed files under `static/_vercel/immutable/` plus `.vercel/output/immutable.json` (`{"version":1,"hashes":{...}}`) survive across deployments. Factor `VERCEL_HASH_SALT` into the hashes. ([Primitives](https://vercel.com/docs/build-output-api/primitives))
- **Skew protection:** a BOA can set `deploymentId` in `config.json`. Other frameworks append `?dpl=$VERCEL_DEPLOYMENT_ID` or an `x-deployment-id` header when `VERCEL_SKEW_PROTECTION_ENABLED=1`. ([Skew Protection](https://vercel.com/docs/skew-protection))
- **Zero-config Rust preset:** it serves `public/` through the `filesystem` route phase before the catch-all. ([frameworks.ts](https://github.com/vercel/vercel/blob/155eacfa16840e68ae54bc50ee72fc8e16733857/packages/frameworks/src/frameworks.ts), [standalone-server.ts](https://github.com/vercel/vercel/blob/155eacfa16840e68ae54bc50ee72fc8e16733857/packages/rust/src/standalone-server.ts))
- **Bundling extra files:** files needed at runtime go inside the `.func` directory (BOA) or `includeFiles` (zero-config). The filesystem is read-only with writable `/tmp` up to 500 MB. ([Runtimes](https://vercel.com/docs/functions/runtimes))

### Cold start, bundle and size limits
- **Size and resources:** 250 MB uncompressed per function (the "large functions" 5 GB beta covers Node.js, Bun and Python only). Memory is 2 GB/1 vCPU by default, with a maximum of 2 GB on Hobby and 4 GB/2 vCPU on Pro/Enterprise. There are 1,024 file descriptors per instance. ([Limits](https://vercel.com/docs/functions/limitations))
- **Duration:** 300 s by default. The maximum is 300 s on Hobby and 800 s on Pro/Enterprise. The 1,800 s beta applies to "specific Node.js, Bun, and Python" versions only. ([Limits](https://vercel.com/docs/functions/limitations))
- **Request body:** 4.5 MB. The 20 MiB beta covers Node.js, Python and Bun only, so Rust gets 4.5 MB. ([Limits](https://vercel.com/docs/functions/limitations))
- **Cold starts:** Vercel publishes no Rust-specific numbers. Fluid applies "function pre-warming on production deployments". ([Fluid compute](https://vercel.com/docs/fluid-compute)) Archived functions (not invoked within 2 weeks in production or 3 days in preview) add "at least 1 second". ([Runtimes](https://vercel.com/docs/functions/runtimes)) `vercel_runtime` reports `initDuration: 0`. Standalone mode adds a proxy spawn and a 50 ms TCP poll loop (source only).
- **Function count:** the Hobby plan allows 12 functions per deployment for non-framework `api/` projects. A BOA with one function, symlinked where needed, avoids this. ([Runtimes](https://vercel.com/docs/functions/runtimes))

### Cache primitives
- **CDN:** `Cache-Control` `s-maxage` / `stale-while-revalidate` / `stale-if-error`, `CDN-Cache-Control`, and `Vercel-CDN-Cache-Control` (Vercel-only, not forwarded). `Vary` works, but high-cardinality headers such as `Cookie` are refused.
  - Cacheable responses: `GET`/`HEAD`, no `Authorization`, status 200/404/410/301/302/307/308, ≤10 MB, no `set-cookie`, max 1 year.
  - ([CDN cache](https://vercel.com/docs/caching/cdn-cache))
- **Runtime Cache:** regional and ephemeral, with a 2 MB item limit, 128 tags and 256-byte tags. Its only documented API is `getCache` from `@vercel/functions`. ([Runtime Cache](https://vercel.com/docs/runtime-cache)) In source, `getCache`, `invalidateByTag` and `addCacheTag` read `globalThis[Symbol.for('@vercel/request-context')]`, which the JS bridge injects. The `RUNTIME_CACHE_ENDPOINT` / `RUNTIME_CACHE_HEADERS` env-var path is the build-time fallback (`BuildCache`). ([cache/index.ts](https://github.com/vercel/vercel/blob/155eacfa16840e68ae54bc50ee72fc8e16733857/packages/functions/src/cache/index.ts), [get-context.ts](https://github.com/vercel/vercel/blob/155eacfa16840e68ae54bc50ee72fc8e16733857/packages/functions/src/get-context.ts), [purge/index.ts](https://github.com/vercel/vercel/blob/155eacfa16840e68ae54bc50ee72fc8e16733857/packages/functions/src/purge/index.ts)) `vercel_runtime` exposes no cache API. **Runtime Cache is not available to Rust functions.**
- **ISR/prerender cache:** see above.

### What the build step has to produce (next.rs Vercel adapter)
1. Release-build the server binary for `x86_64-unknown-linux-gnu` (or `aarch64` with `architecture: "arm64"`). Use `cargo zigbuild` when building off-Linux. The binary's `main` calls `vercel_runtime::run(adapter_service)`.
2. Build the `wasm32` islands, then hash the JS/WASM/CSS into `static/_vercel/immutable/...` and write `immutable.json`.
3. Copy `public/` into `.vercel/output/static/`. Write fully static SSG pages there too, or as prerenders with `expiration: false`.
4. Write `.vercel/output/functions/index.func/{executable, .vc-config.json}` with `runtime: "executable"`, `handler: "executable"`, `runtimeLanguage: "rust"`, `supportsResponseStreaming: true`, and optionally `maxDuration`, `memory` and `regions`. Include any runtime files (templates, manifests) in the same `.func`.
5. For each ISR/SSG route: a `<route>.func` symlink to `index.func`, plus `<route>.prerender-config.json` (`expiration`, `bypassToken` generated per build, `allowQuery`, `sourcePath`) and optionally `<route>.prerender-fallback.html` from the build-time render.
6. Write `config.json` with `version: 3`, `framework: {slug: "next-rs", version}`, and `routes`: redirects/headers, then `{handle: "filesystem"}`, then dynamic-route rewrites to `/index`. Add `deploymentId` for skew protection if wanted.
7. Deploy with `vercel deploy --prebuilt`, or with a Vercel build command that installs `rustup` first.

## Constraints on the next.rs core

| Constraint | Why (source) | Consequence for the spec |
|---|---|---|
| The Vercel adapter runs tokio + hyper 1 | `vercel_runtime::run` is built on `tokio::net::TcpListener` + `hyper::server::conn::http1` ([lib.rs](https://docs.rs/crate/vercel_runtime/2.4.1/source/src/lib.rs)). Standalone mode needs any server on `$PORT`. | Fine: tokio lives in the `next-rs-vercel` adapter crate. The core stays runtime-agnostic. `Platform` timers and files are implemented with tokio in that crate. |
| Service future must be `Send`, service `Clone + 'static` | `run` bounds ([lib.rs](https://docs.rs/crate/vercel_runtime/2.4.1/source/src/lib.rs)) | Rendering futures must not hold `!Send` values (`Rc`, `RefCell` borrows) across `.await` on the server path. This conflicts with Cloudflare Workers, whose futures are `!Send`. The core should be generic over Send-ness or always produce `Send` futures. **Flag for the Workers ticket.** |
| Response body `Send + Sync + 'static`, `Bytes` data, boxed error | `ResponseBody(BoxBody<Bytes, Box<dyn Error+Send+Sync>>)`, `From<StreamBody<T: Send+Sync>>` ([types.rs](https://docs.rs/crate/vercel_runtime/2.4.1/source/src/types.rs)) | The core's streaming body should be `http_body::Body<Data = Bytes>` and `Send + Sync`. Otherwise the adapter has to pump it through an mpsc channel, as `vercel_runtime::axum` does. |
| Request is `hyper::Request<Incoming>` | `pub type Request = hyper::Request<hyper::body::Incoming>` | The adapter maps it into the core's `http::Request<B>`. The core must accept any body `B: http_body::Body`, not a concrete type. |
| Background work must be registered | `AppState::wait_until` delays the IPC `end`. Standalone mode has no `waitUntil` ([CHANGELOG](https://github.com/vercel/vercel/blob/155eacfa16840e68ae54bc50ee72fc8e16733857/packages/rust/CHANGELOG.md)). | `Platform` needs `wait_until(impl Future)` (it maps onto Workers `ctx.waitUntil` as well). Don't rely on a detached spawned task outliving the response. |
| Concurrent requests in one process | Fluid compute. `run` spawns a task per connection. `maxConcurrency` exists (source only). | No per-request globals. `Platform` and app state must be `Send + Sync`. |
| No platform KV/Runtime Cache from Rust | Bridge-injected only ([get-context.ts](https://github.com/vercel/vercel/blob/155eacfa16840e68ae54bc50ee72fc8e16733857/packages/functions/src/get-context.ts)) | On Vercel the `#[cache]` data cache would be per-instance memory or an external store, plus the CDN and ISR layers. Cross-instance tag invalidation needs `Vercel-Cache-Tag` + the REST purge API (token in an env var) or `x-prerender-revalidate`. **Feeds the caching/SSG/PPR ticket.** |
| Middleware cannot run before the cache in Rust | Routing Middleware is Node/Bun/Python. BOA middleware is an Edge function ([Routing Middleware](https://vercel.com/docs/routing-middleware), [Features](https://vercel.com/docs/build-output-api/features)). | next.rs middleware runs in-process, so it is skipped for `static/` files and CDN/ISR hits. **Feeds the middleware ticket.** |
| PPR has no documented BOA primitive | `chain` is used only by Next.js ([prerender.ts](https://github.com/vercel/vercel/blob/155eacfa16840e68ae54bc50ee72fc8e16733857/packages/build-utils/src/prerender.ts)) | PPR on Vercel is either "use undocumented `chain`" (risky) or a fallback: serve the static shell from the CDN and stream the dynamic parts from the function in one request. Decide in the caching/PPR ticket. |
| Read-only filesystem, files bundled per `.func` | ([Runtimes](https://vercel.com/docs/functions/runtimes)) | `Platform::files` reads from the bundle directory. Writes go to `/tmp` only. |

## Open questions (need a throwaway deploy, not more reading)

1. Does a prerender whose `.func` uses `runtime: "executable"` behave as ISR, including fallback, `expiration` and `x-prerender-revalidate`?
2. Does a `Vercel-Cache-Tag` header on a prerender response tag the ISR entry so that a REST tag purge revalidates it?
3. Does Vercel send concurrent requests to one Rust instance (Fluid "optimized concurrency" is documented only for Node.js and Python), and does `maxConcurrency` in `.vc-config.json` change that?
4. What are real cold-start times for a release `vercel_runtime` binary of realistic size?

## Sources

- Vercel docs (all fetched 2026-12-02):
  - [Rust runtime](https://vercel.com/docs/functions/runtimes/rust)
  - [Runtimes](https://vercel.com/docs/functions/runtimes)
  - [Go runtime](https://vercel.com/docs/functions/runtimes/go)
  - [Wasm](https://vercel.com/docs/functions/runtimes/wasm)
  - [Edge runtime](https://vercel.com/docs/functions/runtimes/edge)
  - [Container runtime](https://vercel.com/docs/functions/runtimes/container)
  - [Fluid compute](https://vercel.com/docs/fluid-compute)
  - [Functions limits](https://vercel.com/docs/functions/limitations)
  - [Platform limits](https://vercel.com/docs/limits)
  - [Streaming](https://vercel.com/docs/functions/streaming)
  - [BOA v3 primitives](https://vercel.com/docs/build-output-api/primitives)
  - [BOA configuration](https://vercel.com/docs/build-output-api/configuration)
  - [BOA features](https://vercel.com/docs/build-output-api/features)
  - [ISR](https://vercel.com/docs/incremental-static-regeneration)
  - [CDN cache](https://vercel.com/docs/caching/cdn-cache)
  - [Purge / cache tags](https://vercel.com/docs/caching/cdn-cache/purge)
  - [REST invalidate-by-tag](https://vercel.com/docs/rest-api/edge-cache/invalidate-by-tag)
  - [Runtime Cache](https://vercel.com/docs/runtime-cache)
  - [Routing Middleware](https://vercel.com/docs/routing-middleware)
  - [Skew Protection](https://vercel.com/docs/skew-protection)
- Source, `vercel/vercel` @ [`155eacf`](https://github.com/vercel/vercel/tree/155eacfa16840e68ae54bc50ee72fc8e16733857):
  - `packages/rust/src/{index.ts, standalone-server.ts, lib/compile.ts, lib/rust-toolchain.ts}` and `packages/rust/CHANGELOG.md`
  - `internals/ipc-proxy/{src/index.ts, bootstrap/proxy.go, bootstrap/utils.go}`
  - `internals/builder-orchestration/src/write-build-result.ts`
  - `packages/build-utils/src/{lambda.ts, prerender.ts, max-concurrency.ts}`
  - `packages/frameworks/src/frameworks.ts`
  - `packages/functions/src/{get-context.ts, cache/index.ts, purge/index.ts}`
  - `packages/next/src/utils.ts`
- Crate `vercel_runtime` 2.4.1: [source on docs.rs](https://docs.rs/crate/vercel_runtime/2.4.1/source/) and [crates.io versions](https://crates.io/api/v1/crates/vercel_runtime).
- Community runtime (deprecated, archived): [vercel-community/rust](https://github.com/vercel-community/rust).
