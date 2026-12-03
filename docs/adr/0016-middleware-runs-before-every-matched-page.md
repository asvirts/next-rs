# Middleware runs before every page it matches, cached pages included

`middleware.rs` runs inside the app's server function on every adapter. Every request whose path matches its `MATCHER` goes through it, including requests for prerendered and ISR pages. On Workers and self-host this costs nothing extra: prerendered routes already run the Worker first, and the self-host ResponseCache sits behind middleware. On Vercel, a static page that middleware matches is no longer served by a prerender function from the CDN. The adapter routes it to the Rust function, which runs middleware and then serves the prerendered HTML from the DataCache. `cargo next build` lists every static page that lost CDN serving this way, so a narrower `MATCHER` can win it back.

We chose this because middleware is where auth gates live: a layout can't gate its page ([Rendering pipeline](https://github.com/asvirts/next-rs/issues/12)), and every action passes through middleware (ADR-0007). A gate that silently doesn't run on one adapter, or on any page that happens to prerender, fails open. Vercel's own Routing Middleware runs before its cache, but it can't be Rust: it runs on Node, Bun, Python or the Edge runtime ([Vercel deploy options for a Rust framework](https://github.com/asvirts/next-rs/issues/3)). Evidence: [Middleware: API and where it runs per adapter](https://github.com/asvirts/next-rs/issues/32).

## Considered Options

- **Skip cached pages on Vercel only:** static pages always stay on the CDN, but middleware means something different per adapter, and a prerender can bypass a gate.
- **Never run before cached pages, on any adapter:** consistent, but a static page could never be gated, and whether a page is static is inferred (ADR-0014), so adding a `#[cache]` could silently remove a gate.
- **Compile middleware to a Vercel Edge function:** Rust can't target Vercel's middleware runtimes, and it would need a second runtime, which [Settle the ambiguous App Router items](https://github.com/asvirts/next-rs/issues/14) ruled out.

## Consequences

- On Vercel, every static page that middleware matches costs a function invocation per view, as PPR pages already do (ADR-0015).
- The matcher has to be static (`pub const MATCHER`) so the adapters can decide at build time which pages bypass the function.
- The DataCache stores those pages' HTML on Vercel, beside shells and `#[cache]` entries.
