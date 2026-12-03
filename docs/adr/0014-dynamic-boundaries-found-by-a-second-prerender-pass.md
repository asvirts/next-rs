# Dynamic boundaries are found by a warm-cache second prerender pass

Every page is static unless something in it can't be known at build time. `cargo next build` finds those parts by prerendering each page twice with a build-time Platform. Pass 1 renders normally and fills every `#[cache]` entry it reads. Pass 2 renders again with those caches warm, so cached reads complete in a single poll. The executor polls the render future until it makes no more progress on its own, and then stops. Anything still pending at that point becomes a **dynamic boundary** at its nearest Suspense boundary: uncached I/O such as a `sqlx` query or a `reqwest` call not wrapped in `#[cache]`, or a request read (`cookies()`, `headers()`, `query`, `connection()`), which never completes during a prerender. Everything else, including Suspense content whose data is cached, is prerendered into the shell. A dynamic read with no Suspense boundary above it makes the whole route dynamic, and the build lists the route with the reason and file:line. Static `GET` route handlers follow the same test.

We chose this because it gives Next 16's Cache Components rule ("static unless it reads the request or does uncached I/O") without asking authors to mark anything. Rust can't detect non-deterministic reads the way JS can't either (#14 ruled out `io()`), but it doesn't need to. The render is one future that next.rs polls itself, with no spawning (#12), so "still pending once caches are warm" is observable. A DB query nobody remembered to cache becomes a dynamic boundary instead of build-time data frozen into the page. Evidence: [Caching, SSG and PPR model](https://github.com/asvirts/next-rs/issues/26) and [Rendering pipeline](https://github.com/asvirts/next-rs/issues/12).

## Considered Options

- **Explicit marks only** (single pass; only request APIs make a dynamic boundary): simpler, but forgetting `connection()` before a query silently bakes build-time data into the page.
- **Dynamic by default, with prerendering as an opt-in:** never stale by accident, but most sites would lose SSG and PPR, and #14 ruled out segment-config exports for the opt-in.
- **A build error for dynamic reads outside Suspense** (Next 16): every route would get a shell, but quick pages that read `cookies()` at the top couldn't build without ceremony. It may come back later as a strict mode.

## Consequences

- Every prerender costs two renders. Pass 1's I/O runs at build time, so the build needs access to the data sources static pages read.
- The test relies on real I/O futures returning `Pending` on their first poll, which holds for sockets. I/O that can complete synchronously (an in-process store) could be misclassified as static, and should be checked when the executor is built.
- A request API called during a prerender returns a future that never completes, rather than an error, so code above the Suspense boundary keeps running.
- `#[cache]` scopes can't read request data. Callers pass the values in as arguments, and those values become part of the key.
