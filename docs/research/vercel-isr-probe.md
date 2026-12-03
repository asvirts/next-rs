# Vercel ISR, cache tags and streaming with a Rust function: probe results

For [Verify ISR and cache tags with a Rust function on Vercel](https://github.com/asvirts/next-rs/issues/15), following up the open questions in [`vercel-deploy.md`](https://github.com/asvirts/next-rs/blob/research/vercel-deploy/docs/research/vercel-deploy.md). This branch is throwaway and is never merged.

- **Live probe:** https://next-rs-isr-probe.vercel.app (Vercel project `next-rs-isr-probe` on the personal Hobby team, left up to click around).
- **Run:** 2026-12-03 01:24–01:27 UTC, region `iad1`, `vercel` CLI 68.0.0, `vercel_runtime` 2.4.1, rustc 1.100.0.
- **Code:** [`vercel-isr-probe/`](vercel-isr-probe/). It is one Rust binary ([`src/main.rs`](vercel-isr-probe/src/main.rs)) that serves every route. [`build.sh`](vercel-isr-probe/build.sh) writes `.vercel/output` by hand, the way `cargo next build` would. It's deployed with `vercel deploy --prebuilt --prod`.

## Setup

- **Binary:** `x86_64-unknown-linux-musl`, statically linked with `rust-lld` from macOS. That's 2.1 MB, needs no Docker or zig, and starts fine on Vercel. A next.rs adapter can cross-compile this way, so `cargo-zigbuild` isn't required.
- **Function config:** `functions/index.func/{executable, .vc-config.json}` with `{"runtime":"executable","handler":"executable","runtimeLanguage":"rust","supportsResponseStreaming":true,"architecture":"x86_64"}`. That's the shape `vercel build` writes for `@vercel/rust`.
- **Prerender routes:** each one is a `<name>.func` symlink to `index.func` plus a `<name>.prerender-config.json` holding `expiration` and a 48-character `bypassToken`:

  | Route | `expiration` | Response headers set by the function |
  | --- | --- | --- |
  | `/isr-time` | `30` | `Vercel-Cache-Tag: probe-time` |
  | `/isr-demand` | `false` | `Vercel-Cache-Tag: probe-demand` |
  | `/isr-tag` | `false` | `Vercel-Cache-Tag: probe-tag` |
  | `/isr-stream` | `60` | streamed body, `Vercel-Cache-Tag: probe-isr-stream` |

- **Routing:** `config.json` is `[{handle: filesystem}, {src: "/(.*)", dest: "/index"}]`, so every other path goes to the dynamic function.
- **Control routes, not prerendered:**
  - `/cdn-tag` sets `Vercel-CDN-Cache-Control: max-age=3600` and `Vercel-Cache-Tag: probe-cdn`.
  - `/stream` streams 6 chunks, 1 s apart.
  - `/slow` holds for 2 s.
- **Fingerprint:** every body prints `rendered_at_ms`, a per-process `instance` id, `uptime_ms`, a per-process `render_no` and `in_flight`. That shows whether a response is a fresh render or a cached one.

## Results

### 1. An `executable` (Rust) function works as an ISR prerender function: yes

| Step | `x-vercel-cache` | Render |
| --- | --- | --- |
| `/isr-time` 1st GET | `MISS` | new (render 3) |
| `/isr-time` 2nd GET | `HIT` | same render 3 |

- The function sees the original path (`/isr-time`) and no `x-matched-path`.
- Vercel strips `Vercel-Cache-Tag` from the client response.
- Vercel sets `cache-control: public, max-age=0, must-revalidate` on prerender responses.

### 2. Time-based revalidation (`expiration`): works as stale-while-revalidate

With `expiration: 30`, the first GET 51 s after the render gets `STALE` and the old body (`age: 51`). That GET also triggers a background regeneration, and the next GET is a `HIT` on the new render (`age: 2`).

### 3. On-demand revalidation (`bypassToken` + `x-prerender-revalidate`): works, synchronously

| Request to `/isr-demand` (`expiration: false`) | `x-vercel-cache` | Body |
| --- | --- | --- |
| GET with `x-prerender-revalidate: <token>` | `REVALIDATED` | new render, returned in the same response |
| plain GETs afterwards | `HIT` | the new render |
| GET with a wrong token | `HIT` | old render (the header is ignored) |
| HEAD with the token | `REVALIDATED` | also regenerates |

### 4. `Vercel-Cache-Tag` from a Rust prerender function tags the ISR entry: yes

| Step on `/isr-tag` (`expiration: false`) | `x-vercel-cache` | Render |
| --- | --- | --- |
| GET, GET | `MISS`, `HIT` | render 15 |
| `POST /v1/edge-cache/invalidate-by-tags` with `{"tags":["probe-tag"],"target":"production"}` | — | HTTP 200 |
| GET 3 s later | `STALE` | old render 15; regeneration starts in the background |
| GET, GET | `HIT`, `HIT` | new render 19 |

- **Selective:** purging the unrelated tag `probe-unrelated` left `/isr-tag` and `/isr-demand` as `HIT` with their old renders.
- **Same as the CDN path:** the non-ISR `/cdn-tag` route gave the identical `STALE` → `HIT` sequence, so ISR entries and header-cached CDN entries purge the same way.
- **Semantics:** a tag purge is stale-while-revalidate, not a hard delete. The first request after a purge still gets the old content. That's the documented behaviour of `invalidate-by-tags`. A "delete now" call (`dangerously-delete-by-tags`) exists but wasn't tested.

### 5. Streamed HTML through `vercel_runtime::run`: unbuffered on dynamic routes, buffered whole on ISR routes

- **Dynamic `/stream`:** `transfer-encoding: chunked`. Headers arrive at about 240 ms, then each chunk arrives about 1 s after the one before it: 287, 1351, 2273, 3236, 4237 and 5443 ms. Calling `run` with our own service doesn't buffer; only the Axum `VercelLayer` does.
- **The early `end` IPC message is harmless here.** `vercel_runtime` sends `end` as soon as the handler returns the response head, not when the body finishes. A 5 s stream still arrived complete, so it doesn't truncate streamed bodies.
- **ISR `/isr-stream`:** a forced revalidation with 3 chunks, 0.5 s apart, came back `REVALIDATED` with no `transfer-encoding`, `content-length: 2423`, and every chunk arriving at the same moment (1686 ms). The prerender layer collects the function's whole body before it responds and caches it whole. Later GETs are `HIT`s with `content-length`.
- **For PPR:** an ISR entry can't stream a shell followed by dynamic holes. Next.js gets that from the undocumented prerender `chain` field (static shell, then a streaming function). `chain` with an `executable` function is still untested.

### 6. Extras (not asked by the ticket)

- **Concurrency:** 6 simultaneous `/slow` requests (2 s each) went to 6 different instances, each with `in_flight=1`. Two instances were warm and four started fresh, each serving its first request 7–9 ms after the process started. Fluid's in-instance concurrency doesn't apply to the `executable` runtime by default. `maxConcurrency` in `.vc-config.json` wasn't tried.
- **Cold start:** a fresh instance's process is ready within about 10 ms of starting. End-to-end cold-start latency, including Vercel's provisioning, wasn't isolated.

## What this means for next.rs

- **ISR path:** the Vercel adapter can rely on BOA prerender functions backed by the single Rust `executable` for SSG/ISR, including `expiration`, a per-build `bypassToken`, and `x-prerender-revalidate` for path revalidation (`next::revalidate(Route)`).
- **Tag revalidation on Vercel** means the function emits `Vercel-Cache-Tag` and the framework calls the REST `invalidate-by-tags` API with a token from the environment. That works for ISR entries and CDN-cached responses alike. Purges are stale-while-revalidate, project-wide and per environment.
- **Streaming:** streaming SSR works on dynamic routes. Prerendered or ISR pages are delivered whole. So PPR on Vercel needs `chain` (unverified for Rust) or another shell-plus-dynamic composition. That's for the caching/SSG/PPR design to decide.
- **Concurrency:** each instance serves one request at a time by default, which removes most of the "state safe under concurrent requests in one process" pressure on Vercel. Correctness still can't depend on it, because self-host and other adapters are concurrent.
