# PPR is composed in the function, not at the CDN

A page with dynamic boundaries (ADR-0014) is served the same way on every adapter. The server function always runs. It writes the cached shell from the DataCache at once, then renders the page's tree. Shell components hit warm `#[cache]` entries, so this is cheap. The function drops its own shell output and streams only the dynamic boundaries, as out-of-order Suspense chunks in the ADR-0005 format. Fully static pages, with no dynamic boundaries, are still served from the platform's page cache: Vercel prerender functions, Workers Cache seeded from static assets, or the self-host ResponseCache.

We chose this because Vercel buffers ISR responses whole ([Verify ISR and cache tags with a Rust function on Vercel](https://github.com/asvirts/next-rs/issues/15)), so a shell can't stream out of an ISR entry. The CDN-level fix is the undocumented prerender `chain` field, which hasn't been tested with a Rust `executable`. Workers and self-host need in-function composition anyway, so one path works everywhere and nothing depends on undocumented behaviour. Rust cold starts measured 7–9 ms, so the time to first byte stays close to a CDN hit. Evidence: [Caching, SSG and PPR model](https://github.com/asvirts/next-rs/issues/26).

## Considered Options

- **Vercel `chain` first** (the CDN serves the shell and chains to the function for the dynamic boundaries): the fastest first byte on Vercel, but it relies on an undocumented field and still needs the in-function path on other adapters. It stays a later Vercel optimization.

## Consequences

- PPR pages cost a function invocation per view, even when the shell is cached.
- The DataCache stores shells as well as `#[cache]` entries. On Vercel, where that cache lives is still open ([Shared data cache for a Rust function on Vercel](https://github.com/asvirts/next-rs/issues/30)).
- The streamed dynamic boundaries must match the cached shell's boundary IDs, so IDs come from tree position and never from data.
- A shell takes the shortest lifetime of the entries it read, and carries their tags.
