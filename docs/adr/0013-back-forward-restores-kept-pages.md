# Back and Forward restore kept pages with their islands still alive

When a soft navigation swaps out a layout's children region (ADR-0005), the router doesn't throw the removed DOM away. It keeps the last 3 such regions detached in memory, with their islands still hydrated and their signals alive. Back or Forward to one of those history entries re-attaches the region as it was: form input, open tabs, island state and scroll position are all intact, and no request is made. Islands can read a reactive `next::visible()` to pause timers or subscriptions while their page is kept off-screen. Older history entries fall back to the router cache, reusing a cached response whatever its age, or refetch. Any revalidation in a server action response purges the router cache and drops every kept page, as does `router.refresh()`.

We chose this because the browser's own bfcache does it for full page loads, so a soft-navigation app that remounts on Back feels worse than a plain multi-page site. Next 16 does the same thing with React Activity, keeping recent routes mounted but hidden. In next.rs it's cheap: the router already holds the region it swaps out, and islands are self-contained `<next-island>` elements, so re-attaching them needs no re-render. Evidence: [Client router: cache, prefetch, history and scroll](https://github.com/asvirts/next-rs/issues/22).

## Considered Options

- **Re-apply the cached response** (Next 15): simpler, with no detached-DOM lifetime to manage. But islands remount with fresh state, so a half-written reply on a page you stepped away from is lost.
- **Always refetch:** always fresh, but slow, and it loses state. That feels broken next to bfcache.
- **Keep regions after a revalidation and refetch them on Back:** Back stays instant, but it flashes stale data, and the refetch swap loses island state anyway.

## Consequences

- Kept islands keep running while off-screen. Effects and timers that must stop should watch `next::visible()`. The limit of 3 bounds the memory cost.
- After a mutation, Back refetches and loses that page's island state. Correct data wins over preserved state.
- Hydration IDs and `<next-island>` keys must stay unique across kept pages and the visible page, because detached and attached islands share one runtime.
