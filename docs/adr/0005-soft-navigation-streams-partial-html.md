# Soft navigation streams partial HTML, not a flight payload

A `<Link>` soft navigation fetches the target URL with a header naming the deepest layout the client already shows. The server answers with the same streamed HTML it uses for a first load, limited to the segments below that layout: the same out-of-order Suspense templates and inline swap script, plus a head chunk carrying the merged metadata. The client replaces that layout's children region, and new islands hydrate when their `<next-island>` elements connect. The router lives in the inline JS loader, not in the WASM bundle, so soft navigation works on pages that have no islands.

We chose this because next.rs ships no client-side renderer for server components: only islands run in the browser (ADR-0001). An RSC-style flight payload, a serialized view tree, would need a second wire format and a tree-to-DOM renderer for server output in the client, the "double data" that islands-first frameworks avoid. Reusing the HTML writer means one rendering path, one streaming mechanism, and islands in shared layouts that keep their state because their DOM is never touched. Evidence: [Prior art: SSR streaming, hydration, islands, server functions](https://github.com/asvirts/next-rs/issues/6) and [Rendering pipeline](https://github.com/asvirts/next-rs/issues/12).

## Considered Options

- **A structured payload (flight-like JSON or binary view tree):** allows finer-grained updates and client-side merging, but needs a second format, a client renderer for server views, and extra WASM or JS.
- **Full page loads in v0.1:** the simplest, but islands in layouts would lose their state on every navigation and the layout would re-render each time.

## Consequences

- The smallest unit a navigation can replace is a segment's children region. Updating part of a page in place (Next's `router.refresh()` with a fine-grained merge) isn't possible, so a refresh re-renders the changed segments.
- Server rendering and soft navigation can't drift apart: there's one writer, so a bug fixed in one is fixed in both.
- The JS loader grows to hold the router; the client router cache, prefetch and scroll restoration build on this format.
