# The server core is `Send`; the Workers adapter wraps JS futures

Pages, server components, server actions and route handlers must produce `Send` futures, and the core's `tower::Service` is `Clone + Send + 'static`. On Cloudflare Workers every JS-backed future (KV, R2, Cache, fetch) is `!Send`. So the Workers adapter and its Platform capability impls wrap those futures in `SendWrapper`, which is sound only because a Workers isolate is single-threaded. App code that goes through the Platform never sees the wrapper.

We chose this because Vercel's `vercel_runtime` and multi-threaded tokio (the Vercel and self-host adapters) require `Send` futures, and so do axum and Leptos. Most server-side libraries, such as database pools and tower layers, assume it too. Evidence: [Vercel deploy options for a Rust framework](https://github.com/asvirts/next-rs/issues/3), [Rust on Cloudflare Workers](https://github.com/asvirts/next-rs/issues/4) and [Crate and workspace layout, and the Platform trait](https://github.com/asvirts/next-rs/issues/10).

## Considered Options

- **A `?Send` core:** Workers would run natively with no wrappers, and `Rc` across `.await` would be fine. Rejected because Vercel and self-host would then need a thread-per-core local executor with requests handed to it (actix-style), which means more adapter code, departing from `vercel_runtime` conventions, and bridging every `Send`-requiring library.

## Consequences

- Holding an `Rc` or a `RefCell` guard across `.await` in server code is a compile error (the familiar axum pain).
- App code that calls raw `worker::Env` bindings, rather than Platform capabilities, must wrap them itself (`#[worker::send]`).
- Islands are unaffected: they run single-threaded in the browser, and their Action needn't be `Send` (ADR-0001).
