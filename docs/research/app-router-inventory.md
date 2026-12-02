# Next.js App Router feature inventory (Dec 2026)

Research for [asvirts/next-rs#5](https://github.com/asvirts/next-rs/issues/5) (parent map: [#2](https://github.com/asvirts/next-rs/issues/2)). Researched 2026-12-02.

## TL;DR

- **Version covered: Next.js 16.4.6**, the latest stable release (published 2026-11-09). 16.5 is in release candidates (`v16.5.0-rc.6`, 2026-12-02) and 16.6 canary has started, so 16.5 may ship this month. Sources: [releases](https://github.com/vercel/next.js/releases/tag/v16.4.6), [16.5 RC](https://github.com/vercel/next.js/releases/tag/v16.5.0-rc.6).
- **Counts (160 checklist rows):** 51 in v0.1, 15 out of scope, 94 ambiguous. Of the out-of-scope rows, 5 follow from the map's explicit exclusions: `<Image>`, `next/font`, `images` config, fast refresh, and the HMR fetch cache. The other 10 are marked (N/A) because a founding decision makes them inapplicable, for example JS-bundler, React-runtime, npm and Pages Router options. Many rows group several related options.
- **The model has moved.** Cache Components (`'use cache'`, `cacheLife`, `cacheTag`, PPR) is now the recommended model for every app, and it is on by default in `create-next-app` from 16.4. It becomes the default in Next 17. The older knobs (`dynamic`, `revalidate`, `fetchCache`, `unstable_cache`, `fetch` cache options) count as the "previous model" ([16.4 blog](https://nextjs.org/blog/next-16-4)). The map's `#[cache]` + PPR choice matches where Next is heading.
- **New since the 16.0 era, all ambiguous:** Partial Prefetching (`partialPrefetching`, segment `prefetch`, and the `prefetch()` and `navigation()` stage functions), `ensureStatic`, `instant` validation, `io()`, `catchError`, `next/root-params`, `refresh()`, and `useOffline`. Most of them depend on the open "soft-navigation payload" and "caching, SSG and PPR together" questions.
- **`middleware` is now `proxy`.** `middleware.js` was deprecated in Next 16 and renamed to `proxy.js`, which runs on the Node.js runtime by default ([proxy](https://nextjs.org/docs/app/api-reference/file-conventions/proxy)). The capability is in v0.1, but the name is still open.
- **Main ambiguous clusters:** parallel and intercepting routes (`@slot`, `default`, `(.)`), optional catch-all `[[...slug]]`, `template`, `global-error`, auth interrupts (`forbidden` and `unauthorized`), client navigation hooks (`useRouter`, `usePathname` and so on), `<Form>`, `<Script>`, generated metadata images (`ImageResponse`), `after()`, draft mode, instrumentation, and almost every `next.config` option. That is expected, because "whether there is a `next.config` equivalent" is still open on the map.
- **Clearly v0.1:** the core file conventions (`page`, `layout`, `loading`, `error`, `not-found`, `route`, `[slug]`, `[...slug]`, `(group)`, `public/`), server and client components, streaming with Suspense, server actions, route handlers, proxy (middleware), the `metadata` object and `generateMetadata`, `<Link>` core props, `generateStaticParams`, `'use cache'`, `cacheLife`, `cacheTag`, `revalidatePath`, `revalidateTag`, `updateTag`, PPR, and `typedRoutes`, which the typed `Route` enum covers.

## Method and sources

- The version comes from `gh release list -R vercel/next.js --exclude-pre-releases` (latest: `v16.4.6`).
- The inventory walks every page under `docs/01-app/03-api-reference` in the vercel/next.js repo **at tag `v16.4.6`** ([tree](https://github.com/vercel/next.js/tree/v16.4.6/docs/01-app/03-api-reference)). nextjs.org/docs is built from those pages. The citations below link to the rendered nextjs.org pages (`https://nextjs.org/docs/app/api-reference/...`).
- What changed in each release comes from the blog: [16.0](https://nextjs.org/blog/next-16), [16.2](https://nextjs.org/blog/next-16-2), [16.3](https://nextjs.org/blog/next-16-3), [16.3 Instant Navigations](https://nextjs.org/blog/next-16-3-instant-navigations), and [16.4](https://nextjs.org/blog/next-16-4).
- Shorthand used below: **AR** = `https://nextjs.org/docs/app/api-reference`.

### Classification rules

- **v0.1:** a "Founding decisions" bullet on map #2 names the item or directly implies it (v0.1 features, Routing, Errors, Server, Styling, CLI).
- **Out of scope:** either the map's *Out of scope* section rules it out (image, font, fast refresh), or a founding decision makes it inapplicable. Examples are options for the JS bundler or React runtime, and Pages Router items, since the map says to copy *App Router* conventions. Rows of the second kind are marked **(N/A)**. If you would rather treat those as ambiguous, they are easy to spot.
- **Ambiguous:** the map does not clearly cover the item. These need a human decision. This document does not decide them.
- "Exp." means Next documents the item as experimental or canary.

## 1. File conventions: routing and UI

| Item | What it does | Class | Reason |
|---|---|---|---|
| `page` ([AR/file-conventions/page](https://nextjs.org/docs/app/api-reference/file-conventions/page)) | Makes a route segment publicly routable; receives `params` and `searchParams` promises | v0.1 | Routing decision: `page.rs` |
| `layout` + root layout ([layout](https://nextjs.org/docs/app/api-reference/file-conventions/layout)) | Shared UI that wraps child segments and persists across navigation; the root layout holds `<html>`/`<body>` | v0.1 | "nested layouts"; `layout.rs` |
| `loading` ([loading](https://nextjs.org/docs/app/api-reference/file-conventions/loading)) | Wraps the segment in a Suspense boundary and shows an instant fallback | v0.1 | "streaming SSR with loading/Suspense"; `loading.rs` |
| `error` ([error](https://nextjs.org/docs/app/api-reference/file-conventions/error)) | Client error boundary for a segment, with `error` and `reset`/`retry` props | v0.1 | "error boundaries"; `error.rs`; `?` routes here |
| `global-error` ([error#global-error](https://nextjs.org/docs/app/api-reference/file-conventions/error#global-error)) | Root-level error UI that replaces the root layout when the layout itself throws | ambiguous | Map lists `error.rs` only; root-layout failure is not covered |
| `not-found` ([not-found](https://nextjs.org/docs/app/api-reference/file-conventions/not-found)) | UI for `notFound()` and, at the root, for unmatched URLs | v0.1 | "not-found boundaries"; `not_found.rs` |
| `global-not-found` (exp.) ([not-found#global-not-foundjs](https://nextjs.org/docs/app/api-reference/file-conventions/not-found)) | 404 for unmatched URLs that skips layout rendering entirely | ambiguous | Not in the map; experimental in Next |
| `forbidden` / `unauthorized` (exp.) ([forbidden](https://nextjs.org/docs/app/api-reference/file-conventions/forbidden), [unauthorized](https://nextjs.org/docs/app/api-reference/file-conventions/unauthorized)) | 403 and 401 UI boundaries, triggered by `forbidden()` and `unauthorized()` | ambiguous | Map's typed variants are NotFound and Redirect only |
| `route` ([route](https://nextjs.org/docs/app/api-reference/file-conventions/route)) | HTTP handler for a segment (see §6) | v0.1 | "route handlers"; `route.rs` |
| `template` ([template](https://nextjs.org/docs/app/api-reference/file-conventions/template)) | Like a layout, but re-mounted with fresh state on every navigation | ambiguous | Not in the routing list |
| `default` ([default](https://nextjs.org/docs/app/api-reference/file-conventions/default)) | Fallback for a parallel-route slot when its active state cannot be recovered | ambiguous | Only exists for parallel routes (§7) |
| `[slug]` dynamic segment ([dynamic-routes](https://nextjs.org/docs/app/api-reference/file-conventions/dynamic-routes)) | One dynamic path segment passed as a param | v0.1 | Routing decision; typed params |
| `[...slug]` catch-all ([dynamic-routes#catch-all-segments](https://nextjs.org/docs/app/api-reference/file-conventions/dynamic-routes)) | Matches one or more trailing segments | v0.1 | Routing decision `[...rest]` |
| `[[...slug]]` optional catch-all ([dynamic-routes#optional-catch-all-segments](https://nextjs.org/docs/app/api-reference/file-conventions/dynamic-routes)) | Matches zero or more trailing segments | ambiguous | Map lists `[...rest]` only |
| `(group)` route groups ([route-groups](https://nextjs.org/docs/app/api-reference/file-conventions/route-groups)) | Folder left out of the URL; used to share layouts or create multiple root layouts | v0.1 | Routing decision `(group)` (multiple root layouts not stated) |
| `_folder` private folders ([project-structure](https://nextjs.org/docs/app/getting-started/project-structure)) | Opts a folder out of routing so non-route files can be colocated | ambiguous | Not in the map; Rust module layout may make it moot |
| `src/` folder ([src-folder](https://nextjs.org/docs/app/api-reference/file-conventions/src-folder)) | Optional `src/app` location | ambiguous | Project layout not decided |
| `public/` ([public-folder](https://nextjs.org/docs/app/api-reference/file-conventions/public-folder)) | Static files served from the site root | v0.1 | "`public/`" |
| `proxy` (was `middleware`) ([proxy](https://nextjs.org/docs/app/api-reference/file-conventions/proxy), [middleware](https://nextjs.org/docs/app/api-reference/file-conventions/middleware)) | Runs before routing to rewrite, redirect, set headers or respond (see §5). Renamed in v16. | v0.1 | "middleware"; name and API shape are open on the map |
| `instrumentation` ([instrumentation](https://nextjs.org/docs/app/api-reference/file-conventions/instrumentation)) | Server startup hook (`register`) and `onRequestError` for OpenTelemetry and monitoring | ambiguous | Observability not in the map |
| `instrumentation-client` ([instrumentation-client](https://nextjs.org/docs/app/api-reference/file-conventions/instrumentation-client)) | Client-side code that runs before hydration (analytics, error tracking, `onRouterTransitionStart`) | ambiguous | Not in the map |
| `mdx-components` ([mdx-components](https://nextjs.org/docs/app/api-reference/file-conventions/mdx-components)) | Maps MDX elements to components (needed for `@next/mdx`) | ambiguous | MDX not in the map; the docs-site deliverable may want it |
| Pages Router (`pages/`, `_app`, `_document`, …) ([project-structure](https://nextjs.org/docs/app/getting-started/project-structure)) | Legacy router | out of scope (N/A) | Map copies *App Router* conventions |

## 2. Route segment config (exports from `page`/`layout`/`route`)

The current table lists `dynamicParams`, `runtime`, `preferredRegion` and `maxDuration`, plus `ensureStatic` when Cache Components is on. `instant` and `prefetch` are separate Cache-Components-only exports. In v16, `dynamic`, `dynamicParams`, `revalidate` and `fetchCache` were removed under Cache Components, and `experimental_ppr` was removed outright ([route-segment-config](https://nextjs.org/docs/app/api-reference/file-conventions/route-segment-config)). The `dynamicParams` page itself says the option "is not available when Cache Components is enabled" ([dynamicParams](https://nextjs.org/docs/app/api-reference/file-conventions/route-segment-config/dynamicParams)).

| Item | What it does | Class | Reason |
|---|---|---|---|
| `dynamicParams` ([dynamicParams](https://nextjs.org/docs/app/api-reference/file-conventions/route-segment-config/dynamicParams)) | Whether params not returned by `generateStaticParams` render on demand or return 404 | ambiguous | Relates to SSG, but it is a previous-model knob |
| `runtime` ([runtime](https://nextjs.org/docs/app/api-reference/file-conventions/route-segment-config/runtime)) | `'nodejs'`, or the deprecated `'edge'`; not allowed with Cache Components | ambiguous | Map has one runtime-agnostic core plus adapters; picking a runtime per route is not decided |
| `preferredRegion` (deprecated) ([preferredRegion](https://nextjs.org/docs/app/api-reference/file-conventions/route-segment-config/preferredRegion)) | Deployment region hint | ambiguous | Adapter concern; deprecated in Next |
| `maxDuration` ([maxDuration](https://nextjs.org/docs/app/api-reference/file-conventions/route-segment-config/maxDuration)) | Function execution time limit for the platform | ambiguous | Adapter concern, not decided |
| `ensureStatic` ([ensureStatic](https://nextjs.org/docs/app/api-reference/file-conventions/route-segment-config/ensureStatic)) | Fails the build if the shell, prefetch or whole route (`'shell'`, `'prefetch'`, `'navigation'`) would render per request (16.4) | ambiguous | PPR is v0.1; this guard is not mentioned |
| `instant` ([instant](https://nextjs.org/docs/app/api-reference/file-conventions/route-segment-config/instant)) | Opts a segment into dev-time validation that navigations into it render instantly (16.3) | ambiguous | Dev tooling not in the map |
| `prefetch` (segment) ([prefetch config](https://nextjs.org/docs/app/api-reference/file-conventions/route-segment-config/prefetch)) | Per-segment `'partial'` or `'force-disabled'` prefetch strategy (stabilized in 16.3) | ambiguous | Depends on the open soft-navigation payload and router cache |
| Previous model: `dynamic`, `revalidate`, `fetchCache` ([caching-without-cache-components](https://nextjs.org/docs/app/guides/caching-without-cache-components#route-segment-config)) | Segment-level force-static/dynamic, ISR interval and fetch cache defaults | ambiguous | Map picks `#[cache]`; whether to mirror any legacy knob is undecided |

## 3. Rendering and caching

| Item | What it does | Class | Reason |
|---|---|---|---|
| Server Components by default ([use-client](https://nextjs.org/docs/app/api-reference/directives/use-client)) | Components render on the server unless marked client | v0.1 | Component model decision |
| `'use client'` ([use-client](https://nextjs.org/docs/app/api-reference/directives/use-client)) | Marks a client entry point; props must be serializable | v0.1 | Maps to `#[client]` islands with compile-time boundary checks |
| Streaming SSR with `<Suspense>` ([loading](https://nextjs.org/docs/app/api-reference/file-conventions/loading)) | Streams HTML, with fallbacks replaced as content resolves | v0.1 | "streaming SSR with loading/Suspense" |
| Cache Components (`cacheComponents`) ([cacheComponents](https://nextjs.org/docs/app/api-reference/config/next-config-js/cacheComponents)) | Model where data is dynamic by default and `'use cache'` opts in; implements PPR | v0.1 | "data cache + revalidation (`#[cache]`), and PPR" (the model, not necessarily a flag) |
| Partial Prerendering (static shell + streamed dynamic holes) ([cacheComponents](https://nextjs.org/docs/app/api-reference/config/next-config-js/cacheComponents)) | Prerenders a static HTML shell and streams dynamic parts in the same response | v0.1 | "PPR" |
| `'use cache'` ([use-cache](https://nextjs.org/docs/app/api-reference/directives/use-cache)) | Caches a function's or component's output; arguments become the cache key | v0.1 | `#[cache]` |
| `'use cache: private'` ([use-cache-private](https://nextjs.org/docs/app/api-reference/directives/use-cache-private)) | Per-user cache that may read `cookies()`/`headers()`, cached in the browser only | ambiguous | Variant not in the map |
| `'use cache: remote'` ([use-cache-remote](https://nextjs.org/docs/app/api-reference/directives/use-cache-remote)) | Stores entries in a shared remote cache handler instead of in memory | ambiguous | Relates to the `Platform` cache store; the variant split is undecided |
| `cacheLife()` + presets ([cacheLife](https://nextjs.org/docs/app/api-reference/functions/cacheLife)) | Sets `stale`/`revalidate`/`expire` for a cache scope; presets from `seconds` to `max` | v0.1 | "revalidation" (time-based); exact semantics belong to the caching ticket |
| `cacheTag()` ([cacheTag](https://nextjs.org/docs/app/api-reference/functions/cacheTag)) | Tags a cache entry so it can be invalidated on demand | v0.1 | "revalidation by path/tag" (map Not-yet-specified) |
| `revalidatePath()` ([revalidatePath](https://nextjs.org/docs/app/api-reference/functions/revalidatePath)) | Invalidates cached data for a path | v0.1 | Same |
| `revalidateTag(tag, profile)` ([revalidateTag](https://nextjs.org/docs/app/api-reference/functions/revalidateTag)) | Marks a tag stale with stale-while-revalidate; `profile="max"` recommended; the one-argument form is deprecated | v0.1 | Same |
| `updateTag()` ([updateTag](https://nextjs.org/docs/app/api-reference/functions/updateTag)) | Expires a tag immediately inside a Server Action so the user reads their own write | v0.1 | Tag revalidation; whether it is a separate API from `revalidateTag` is a caching-ticket detail |
| `refresh()` ([refresh](https://nextjs.org/docs/app/api-reference/functions/refresh)) | Refreshes the client router from inside a Server Action | ambiguous | Touches the open soft-nav model |
| `generateStaticParams` ([generate-static-params](https://nextjs.org/docs/app/api-reference/functions/generate-static-params)) | Lists dynamic params to prerender at build time | v0.1 | "SSG" |
| ISR with Cache Components ([ISR guide](https://nextjs.org/docs/app/guides/incremental-static-regeneration-cache-components)) | Params that were not prerendered serve a loading shell first, then upgrade to a prerendered page (16.3) | ambiguous | Belongs to "Caching, SSG and PPR together" (open) |
| `connection()` ([connection](https://nextjs.org/docs/app/api-reference/functions/connection)) | Marks the subtree as request-time, excluded from the prerender | ambiguous | PPR needs an equivalent; shape undecided |
| `io()` ([io](https://nextjs.org/docs/app/api-reference/functions/io)) | Marks non-deterministic reads (`Date`, random, sync DB) as request-time under Cache Components | ambiguous | Same as above |
| `prefetch()` / `navigation()` stage functions ([prefetch](https://nextjs.org/docs/app/api-reference/functions/prefetch), [navigation](https://nextjs.org/docs/app/api-reference/functions/navigation)) | Defer a subtree out of the App Shell, or out of per-link prefetches, until navigation (16.4) | ambiguous | Partial Prefetching; depends on the open soft-nav payload |
| Partial Prefetching (`partialPrefetching`) ([partialPrefetching](https://nextjs.org/docs/app/api-reference/config/next-config-js/partialPrefetching)) | `<Link>` prefetches only the static App Shell; `prefetch={true}` fetches more. Part of the Cache Components model since 16.4. | ambiguous | Open soft-nav payload and router cache |
| Route state kept with `<Activity>` ([cacheComponents#navigation-with-activity](https://nextjs.org/docs/app/api-reference/config/next-config-js/cacheComponents)) | Hides previous routes instead of unmounting them, so state survives back navigation | ambiguous | Client router behavior not decided |
| `after()` ([after](https://nextjs.org/docs/app/api-reference/functions/after)) | Schedules work after the response finishes streaming | ambiguous | Needs `waitUntil`-style platform support; not in the map |
| `draftMode()` ([draft-mode](https://nextjs.org/docs/app/api-reference/functions/draft-mode)) | Bypasses static or cached output for CMS previews | ambiguous | Not in the map |
| `next/root-params` ([next-root-params](https://nextjs.org/docs/app/api-reference/functions/next-root-params)) | Reads params above the root layout (for example `[lang]`) from any Server Component (16.3) | ambiguous | Not in the map; typed params may cover it |
| Previous caching model: `fetch` `next.revalidate`/`tags`/`cache`, `unstable_cache`, `unstable_noStore` ([fetch](https://nextjs.org/docs/app/api-reference/functions/fetch), [unstable_cache](https://nextjs.org/docs/app/api-reference/functions/unstable_cache), [unstable_noStore](https://nextjs.org/docs/app/api-reference/functions/unstable_noStore)) | Pre-Cache-Components caching APIs, now documented as the previous model | ambiguous | Map picks `#[cache]`; mirroring is undecided |

## 4. Server Actions

| Item | What it does | Class | Reason |
|---|---|---|---|
| `'use server'` / Server Functions ([use-server](https://nextjs.org/docs/app/api-reference/directives/use-server)) | Marks async functions callable from the client over POST | v0.1 | "server actions"; "server fns" in Core |
| Form `action={serverAction}` with progressive enhancement ([forms guide](https://nextjs.org/docs/app/guides/forms)) | Native `<form>` submits to an action and works before JS loads | v0.1 | Part of server actions |
| Redirect, `notFound` and revalidation from actions ([server-actions guide](https://nextjs.org/docs/app/guides/server-actions)) | Actions can redirect, revalidate and return a fresh RSC payload in one round trip | v0.1 | Server actions plus revalidation; payload format is open |
| `serverActions.allowedOrigins` / `bodySizeLimit` ([serverActions](https://nextjs.org/docs/app/api-reference/config/next-config-js/serverActions)) | CSRF origin allow-list and request body cap | ambiguous | Config surface undecided |
| `useActionState` / `useOptimistic` | React 19 hooks used with actions (React APIs, not Next) | ambiguous | Island-side action state and optimistic UI not specified |

## 5. Proxy (middleware)

| Item | What it does | Class | Reason |
|---|---|---|---|
| `proxy(request)` function ([proxy#exports](https://nextjs.org/docs/app/api-reference/file-conventions/proxy)) | Single root-level function that runs before routes and cached content | v0.1 | "middleware" |
| `config.matcher` ([proxy#matcher](https://nextjs.org/docs/app/api-reference/file-conventions/proxy)) | Path patterns, regex, and `has`/`missing` conditions limiting where proxy runs | v0.1 | Part of middleware; API shape open |
| `NextResponse.next/redirect/rewrite/json`, setting headers and cookies ([next-response](https://nextjs.org/docs/app/api-reference/functions/next-response)) | Response helpers used by proxy and handlers | v0.1 | Middleware + route handlers over `http` types |
| `NextRequest` (`nextUrl`, `cookies`) ([next-request](https://nextjs.org/docs/app/api-reference/functions/next-request)) | Extended Request | v0.1 | Implied; map uses `http` types |
| `waitUntil` / `NextFetchEvent` ([proxy#waituntil-and-nextfetchevent](https://nextjs.org/docs/app/api-reference/file-conventions/proxy)) | Keeps background work alive after the proxy responds | ambiguous | Platform-dependent; not in the map |
| Proxy runtime is Node.js by default; `runtime` export throws ([proxy#runtime](https://nextjs.org/docs/app/api-reference/file-conventions/proxy)) | Where proxy executes | ambiguous | Map lists "where it runs per adapter" as open |
| `skipProxyUrlNormalize` / `skipTrailingSlashRedirect` ([proxy#advanced-proxy-flags](https://nextjs.org/docs/app/api-reference/file-conventions/proxy)) | Raw URL access, and turning off trailing-slash redirects | ambiguous | Config surface undecided |
| `proxyClientMaxBodySize` (exp.) ([proxyClientMaxBodySize](https://nextjs.org/docs/app/api-reference/config/next-config-js/proxyClientMaxBodySize)) | Body size cap when proxying | ambiguous | Config surface undecided |
| Proxy unit-testing helpers (exp.) ([proxy#unit-testing-experimental](https://nextjs.org/docs/app/api-reference/file-conventions/proxy)) | `unstable_doesProxyMatch` and similar test helpers | ambiguous | Testing utilities are a deliverable; scope open |
| `userAgent()` ([userAgent](https://nextjs.org/docs/app/api-reference/functions/userAgent)) | Parses UA (bot, device, browser) from a request | ambiguous | Helper not in the map |

## 6. Route handlers and request APIs

| Item | What it does | Class | Reason |
|---|---|---|---|
| `GET`/`POST`/`PUT`/`PATCH`/`DELETE`/`HEAD`/`OPTIONS` exports ([route#http-methods](https://nextjs.org/docs/app/api-reference/file-conventions/route)) | One function per HTTP method; automatic `OPTIONS`/`405` | v0.1 | "route handlers" |
| `context.params` + `RouteContext` helper ([route#parameters](https://nextjs.org/docs/app/api-reference/file-conventions/route)) | Typed dynamic params for handlers | v0.1 | Typed params decision |
| Streaming and non-UI responses ([route#streaming](https://nextjs.org/docs/app/api-reference/file-conventions/route)) | Return streams, RSS, XML and so on | v0.1 | Route handlers return `http` responses |
| Static `GET` handlers (prerendered via `generateStaticParams`/`'use cache'`) ([route#segment-config-options](https://nextjs.org/docs/app/api-reference/file-conventions/route)) | Build-time output for handlers | ambiguous | SSG is stated for pages; handlers are not mentioned |
| `cookies()` ([cookies](https://nextjs.org/docs/app/api-reference/functions/cookies)) | Read and write request cookies in server code | v0.1 | Implied by actions, handlers and middleware; shape TBD |
| `headers()` ([headers](https://nextjs.org/docs/app/api-reference/functions/headers)) | Read request headers in server code | v0.1 | Same |
| `redirect()` / `permanentRedirect()` ([redirect](https://nextjs.org/docs/app/api-reference/functions/redirect), [permanentRedirect](https://nextjs.org/docs/app/api-reference/functions/permanentRedirect)) | 307/308 (303 in actions) redirects from server code | v0.1 | Errors decision: typed `Redirect` variant |
| `notFound()` ([not-found fn](https://nextjs.org/docs/app/api-reference/functions/not-found)) | Renders the nearest `not-found` | v0.1 | Typed `NotFound` variant |
| `forbidden()` / `unauthorized()` (exp.) ([forbidden](https://nextjs.org/docs/app/api-reference/functions/forbidden), [unauthorized](https://nextjs.org/docs/app/api-reference/functions/unauthorized)) | Render the 403/401 boundaries; needs `authInterrupts` | ambiguous | Not among the map's typed variants |
| `unstable_rethrow()` ([unstable_rethrow](https://nextjs.org/docs/app/api-reference/functions/unstable_rethrow)) | Re-throws Next control-flow errors caught by user `try/catch` | out of scope (N/A) | Errors are `Result` variants, not exceptions |
| `catchError()` ([catchError](https://nextjs.org/docs/app/api-reference/functions/catchError)) | Builds a custom error-boundary component with `retry()` that ignores `redirect`/`notFound` (16.3) | ambiguous | Map has file-based `error.rs` only |

## 7. Parallel and intercepting routes

| Item | What it does | Class | Reason |
|---|---|---|---|
| `@slot` parallel routes ([parallel-routes](https://nextjs.org/docs/app/api-reference/file-conventions/parallel-routes)) | Renders several independently navigable pages in one layout (slots arrive as layout props) | ambiguous | Not in the routing list |
| `default` fallback for slots ([default](https://nextjs.org/docs/app/api-reference/file-conventions/default)) | What an unmatched slot renders on hard navigation | ambiguous | Tied to parallel routes |
| Intercepting routes `(.)`, `(..)`, `(..)(..)`, `(...)` ([intercepting-routes](https://nextjs.org/docs/app/api-reference/file-conventions/intercepting-routes)) | Loads a route inside the current layout while masking the URL (modal pattern) | ambiguous | Not in the routing list; needs soft-nav state |
| `useSelectedLayoutSegment(s)` ([segment](https://nextjs.org/docs/app/api-reference/functions/use-selected-layout-segment), [segments](https://nextjs.org/docs/app/api-reference/functions/use-selected-layout-segments)) | Client hook giving the active child segment(s), including per slot | ambiguous | Client hooks are not in the map |

## 8. Metadata

| Item | What it does | Class | Reason |
|---|---|---|---|
| `metadata` object ([generate-metadata#the-metadata-object](https://nextjs.org/docs/app/api-reference/functions/generate-metadata)) | Static `<head>` fields exported from a layout or page; merged down the tree | v0.1 | "metadata" |
| `generateMetadata()` ([generate-metadata](https://nextjs.org/docs/app/api-reference/functions/generate-metadata)) | Async metadata computed from params and data | v0.1 | "metadata" |
| Metadata fields (title template, description, openGraph, twitter, robots, icons, alternates, verification, appleWebApp, …) ([generate-metadata#metadata-fields](https://nextjs.org/docs/app/api-reference/functions/generate-metadata)) | Typed `<head>` vocabulary | v0.1 | "metadata"; field coverage TBD |
| `viewport` / `generateViewport()` ([generate-viewport](https://nextjs.org/docs/app/api-reference/functions/generate-viewport)) | `<meta viewport>`, `themeColor`, `colorScheme` | v0.1 | Part of the Metadata API |
| Streaming metadata + `htmlLimitedBots` ([generate-metadata#streaming-metadata](https://nextjs.org/docs/app/api-reference/functions/generate-metadata), [htmlLimitedBots](https://nextjs.org/docs/app/api-reference/config/next-config-js/htmlLimitedBots)) | Streams metadata after the initial UI, but blocks for listed bots | ambiguous | Interaction with streaming and PPR not decided |
| Static metadata files: `favicon.ico`, `icon.*`, `apple-icon.*`, `opengraph-image.*`, `twitter-image.*`, `robots.txt`, `sitemap.xml`, `manifest.json` ([metadata files](https://nextjs.org/docs/app/api-reference/file-conventions/metadata)) | Files in `app/` that are served and wired into `<head>` automatically | v0.1 | "metadata" + static serving; little more than `public/` |
| Generated `robots` / `sitemap` / `manifest` (code) ([robots](https://nextjs.org/docs/app/api-reference/file-conventions/metadata/robots), [sitemap](https://nextjs.org/docs/app/api-reference/file-conventions/metadata/sitemap), [manifest](https://nextjs.org/docs/app/api-reference/file-conventions/metadata/manifest)) | `robots.ts` / `sitemap.ts` / `manifest.ts` returning typed objects | ambiguous | Special route files not in the map |
| `generateSitemaps()` ([generate-sitemaps](https://nextjs.org/docs/app/api-reference/functions/generate-sitemaps)) | Splits large sitemaps into several files | ambiguous | Same |
| Generated icons / OG images (`icon.tsx`, `opengraph-image.tsx`) + `ImageResponse` (`next/og`) ([opengraph-image](https://nextjs.org/docs/app/api-reference/file-conventions/metadata/opengraph-image), [image-response](https://nextjs.org/docs/app/api-reference/functions/image-response)) | Renders JSX to PNG at build or request time | ambiguous | This is image *generation*; the map rules out image *optimization* only |
| `generateImageMetadata()` ([generate-image-metadata](https://nextjs.org/docs/app/api-reference/functions/generate-image-metadata)) | Several image variants from one metadata image file | ambiguous | Same |

## 9. `<Link>`, other components, and navigation hooks

| Item | What it does | Class | Reason |
|---|---|---|---|
| `<Link href>` soft navigation ([link](https://nextjs.org/docs/app/api-reference/components/link)) | Client-side navigation that keeps shared layouts | v0.1 | "`<Link>` soft navigation" |
| `<Link replace>` / `scroll` ([link#replace](https://nextjs.org/docs/app/api-reference/components/link)) | Replace history entry instead of push / control scroll-to-top | v0.1 | Core `<Link>` behavior |
| `<Link prefetch>` (`null`/`"auto"`, `true`, `false`) ([link#prefetch](https://nextjs.org/docs/app/api-reference/components/link)) | Viewport prefetch of the shell, or the full route | ambiguous | Prefetch and router cache are part of the open soft-nav question |
| `<Link onNavigate>` ([link#onnavigate](https://nextjs.org/docs/app/api-reference/components/link)) | Callback with `preventDefault()` during SPA navigation (15.3) | ambiguous | Prop surface not decided |
| `<Link transitionTypes>` + View Transitions ([link#transitiontypes](https://nextjs.org/docs/app/api-reference/components/link), [view-transitions guide](https://nextjs.org/docs/app/guides/view-transitions)) | Passes React `addTransitionType` types into the navigation (16.2) | ambiguous | Not in the map |
| `useLinkStatus()` ([use-link-status](https://nextjs.org/docs/app/api-reference/functions/use-link-status)) | Pending state of the parent `<Link>`, for inline indicators | ambiguous | Client hooks not in the map |
| `useRouter()` (`push`, `replace`, `refresh`, `prefetch`, `back`, `forward`, `bfcacheId`) ([use-router](https://nextjs.org/docs/app/api-reference/functions/use-router)) | Programmatic navigation from Client Components | ambiguous | Map names `<Link>` only |
| `usePathname()` ([use-pathname](https://nextjs.org/docs/app/api-reference/functions/use-pathname)) | Current pathname in a Client Component | ambiguous | Client hooks not in the map |
| `useSearchParams()` ([use-search-params](https://nextjs.org/docs/app/api-reference/functions/use-search-params)) | Read-only URL query in a Client Component | ambiguous | Same |
| `useParams()` ([use-params](https://nextjs.org/docs/app/api-reference/functions/use-params)) | Dynamic params in a Client Component | ambiguous | Same; typed params may extend here |
| `useOffline()` (exp.) ([use-offline](https://nextjs.org/docs/app/api-reference/functions/use-offline), [useOffline config](https://nextjs.org/docs/app/api-reference/config/next-config-js/useOffline)) | Offline flag; navigations and actions retry when the connection returns (16.3) | ambiguous | Not in the map |
| `useReportWebVitals()` ([use-report-web-vitals](https://nextjs.org/docs/app/api-reference/functions/use-report-web-vitals)) | Reports Core Web Vitals | ambiguous | Not in the map |
| `useServerInsertedHTML()` ([use-server-inserted-html](https://nextjs.org/docs/app/api-reference/functions/use-server-inserted-html)) | Lets CSS-in-JS libraries inject `<style>` tags during streaming | out of scope (N/A) | Styling is lightningcss/`style!{}`; no JS CSS-in-JS |
| `<Form>` (`next/form`) ([form](https://nextjs.org/docs/app/api-reference/components/form)) | A string `action` turns GET submits into soft navigations; a function `action` calls a Server Action | ambiguous | Plain form + action is v0.1; the `<Form>` component is not mentioned |
| `<Script>` (`next/script`) ([script](https://nextjs.org/docs/app/api-reference/components/script)) | Third-party script loading strategies | ambiguous | Not in the map |
| `<Image>` (`next/image`) ([image](https://nextjs.org/docs/app/api-reference/components/image)) | Image optimization | out of scope | Map Out of scope |
| `next/font` ([font](https://nextjs.org/docs/app/api-reference/components/font)) | Font optimization and self-hosting | out of scope | Map Out of scope |

## 10. `next.config` options that shape the app

The map leaves open whether a `next.config` equivalent exists, so most options here are ambiguous by construction. The source is the [next.config.js index](https://nextjs.org/docs/app/api-reference/config/next-config-js); each option has a page at `AR/config/next-config-js/<name>`.

| Item | What it does | Class | Reason |
|---|---|---|---|
| `cacheComponents` ([cacheComponents](https://nextjs.org/docs/app/api-reference/config/next-config-js/cacheComponents)) | Enables the Cache Components model | v0.1 | The model is v0.1; Next plans to drop the flag in 17 |
| `partialPrefetching` ([partialPrefetching](https://nextjs.org/docs/app/api-reference/config/next-config-js/partialPrefetching)) | App-wide Partial Prefetching | ambiguous | Open soft-nav question |
| `cacheLife` (custom profiles) ([cacheLife config](https://nextjs.org/docs/app/api-reference/config/next-config-js/cacheLife)) | Defines named cache profiles | ambiguous | The profile concept is v0.1; where profiles are configured is open |
| `cacheHandlers` / custom cache handler ([cacheHandlers](https://nextjs.org/docs/app/api-reference/config/next-config-js/cacheHandlers), [incrementalCacheHandlerPath](https://nextjs.org/docs/app/api-reference/config/next-config-js/incrementalCacheHandlerPath)) | Plug in Redis or another store for `'use cache'` and ISR | v0.1 | `Platform` trait "cache store" |
| `cacheMaxMemorySize` ([cacheMaxMemorySize](https://nextjs.org/docs/app/api-reference/config/next-config-js/cacheMaxMemorySize)) | In-memory cache size | ambiguous | Config surface undecided |
| `expireTime` ([expireTime](https://nextjs.org/docs/app/api-reference/config/next-config-js/expireTime)) | CDN `stale-while-revalidate` expire for ISR | ambiguous | Adapter cache mapping is open |
| `staleTimes` (exp.) ([staleTimes](https://nextjs.org/docs/app/api-reference/config/next-config-js/staleTimes)) | Client router cache lifetimes | ambiguous | Router cache is open |
| `prefetchInlining` (exp.) ([prefetchInlining](https://nextjs.org/docs/app/api-reference/config/next-config-js/prefetchInlining)) | Bundles small prefetch responses together | ambiguous | Payload format is open |
| `typedRoutes` ([typedRoutes](https://nextjs.org/docs/app/api-reference/config/next-config-js/typedRoutes)) | Type-checked `href`s | v0.1 | Typed `Route` enum codegen (always on, in Rust) |
| `basePath` ([basePath](https://nextjs.org/docs/app/api-reference/config/next-config-js/basePath)) | Serve the app under a sub-path | ambiguous | Config undecided |
| `assetPrefix` ([assetPrefix](https://nextjs.org/docs/app/api-reference/config/next-config-js/assetPrefix)) | CDN prefix for static assets | ambiguous | Config undecided |
| `trailingSlash` ([trailingSlash](https://nextjs.org/docs/app/api-reference/config/next-config-js/trailingSlash)) | Canonical trailing-slash behavior | ambiguous | Config undecided |
| `redirects` ([redirects](https://nextjs.org/docs/app/api-reference/config/next-config-js/redirects)) | Declarative redirects applied before proxy | ambiguous | Config undecided; could live in middleware |
| `rewrites` ([rewrites](https://nextjs.org/docs/app/api-reference/config/next-config-js/rewrites)) | Declarative rewrites (`beforeFiles`/`afterFiles`/`fallback`) | ambiguous | Same |
| `headers` ([headers](https://nextjs.org/docs/app/api-reference/config/next-config-js/headers)) | Declarative response headers per path | ambiguous | Same |
| `output: 'export'` ([static-exports guide](https://nextjs.org/docs/app/guides/static-exports), [output](https://nextjs.org/docs/app/api-reference/config/next-config-js/output)) | Fully static HTML export | ambiguous | Static export is in the adapter priority list; v0.1 inclusion is not stated |
| `output: 'standalone'` ([output](https://nextjs.org/docs/app/api-reference/config/next-config-js/output)) | Self-contained server bundle for self-hosting | ambiguous | Self-host adapter priority is stated; v0.1 inclusion is not |
| `adapterPath` / Adapter API (stable in 16.2) ([adapterPath](https://nextjs.org/docs/app/api-reference/config/next-config-js/adapterPath), [adapters](https://nextjs.org/docs/app/api-reference/adapters)) | Build-output interface for deployment platforms, including a PPR contract | v0.1 | Concept matches the map's `Platform` trait + adapters |
| `deploymentId` / `generateBuildId` ([deploymentId](https://nextjs.org/docs/app/api-reference/config/next-config-js/deploymentId), [generateBuildId](https://nextjs.org/docs/app/api-reference/config/next-config-js/generateBuildId)) | Version-skew protection and cache busting | ambiguous | Not in the map |
| `supportsImmutableAssets` ([supportsImmutableAssets](https://nextjs.org/docs/app/api-reference/config/next-config-js/supportsImmutableAssets)) | Reuse immutable assets across deploys | ambiguous | Adapter output layout is open |
| `env` (legacy) + `.env*` files ([env](https://nextjs.org/docs/app/api-reference/config/next-config-js/env), [env guide](https://nextjs.org/docs/app/guides/environment-variables)) | Build-time and runtime environment variables | ambiguous | `Platform` provides env; `.env` loading and public-var exposure are undecided |
| `serverActions` ([serverActions](https://nextjs.org/docs/app/api-reference/config/next-config-js/serverActions)) | Allowed origins, body limit | ambiguous | (also listed in §4) |
| `authInterrupts` (canary) ([authInterrupts](https://nextjs.org/docs/app/api-reference/config/next-config-js/authInterrupts)) | Enables `forbidden`/`unauthorized` | ambiguous | Tied to §6 |
| `compress`, `generateEtags`, `poweredByHeader`, `httpAgentOptions` ([compress](https://nextjs.org/docs/app/api-reference/config/next-config-js/compress), [generateEtags](https://nextjs.org/docs/app/api-reference/config/next-config-js/generateEtags), [poweredByHeader](https://nextjs.org/docs/app/api-reference/config/next-config-js/poweredByHeader), [httpAgentOptions](https://nextjs.org/docs/app/api-reference/config/next-config-js/httpAgentOptions)) | HTTP response and server knobs | ambiguous | Server/adapter config undecided |
| `crossOrigin` ([crossOrigin](https://nextjs.org/docs/app/api-reference/config/next-config-js/crossOrigin)) | `crossorigin` attribute on emitted scripts | ambiguous | Config undecided |
| `useLightningcss` (exp.) ([useLightningcss](https://nextjs.org/docs/app/api-reference/config/next-config-js/useLightningcss)) | Lightning CSS instead of PostCSS | v0.1 | Styling decision: always lightningcss (no flag needed) |
| `cssChunking` / `inlineCss` (exp.) ([cssChunking](https://nextjs.org/docs/app/api-reference/config/next-config-js/cssChunking), [inlineCss](https://nextjs.org/docs/app/api-reference/config/next-config-js/inlineCss)) | CSS chunk strategy / inline CSS in `<head>` | ambiguous | "CSS chunked per route" is open |
| `sassOptions` ([sassOptions](https://nextjs.org/docs/app/api-reference/config/next-config-js/sassOptions)) | Sass compiler options | ambiguous | Styling list omits Sass but does not rule it out |
| `logging`, `devIndicators`, `allowedDevOrigins`, `onDemandEntries` ([logging](https://nextjs.org/docs/app/api-reference/config/next-config-js/logging), [devIndicators](https://nextjs.org/docs/app/api-reference/config/next-config-js/devIndicators), [allowedDevOrigins](https://nextjs.org/docs/app/api-reference/config/next-config-js/allowedDevOrigins), [onDemandEntries](https://nextjs.org/docs/app/api-reference/config/next-config-js/onDemandEntries)) | Dev-server logging, overlay and origin knobs | ambiguous | Dev loop details are open |
| `instrumentationClientInject`, `webVitalsAttribution` (exp.) ([instrumentationClientInject](https://nextjs.org/docs/app/api-reference/config/next-config-js/instrumentationClientInject), [webVitalsAttribution](https://nextjs.org/docs/app/api-reference/config/next-config-js/webVitalsAttribution)) | Client instrumentation and vitals attribution | ambiguous | Tied to instrumentation (§1) |
| `exposeTestingApiInProductionBuild` (exp.) + `@next/playwright` `instant()` ([exposeTestingApiInProductionBuild](https://nextjs.org/docs/app/api-reference/config/next-config-js/exposeTestingApiInProductionBuild), [instant-navigation guide](https://nextjs.org/docs/app/guides/instant-navigation)) | E2E helpers asserting instant navigation UI | ambiguous | Testing-utilities scope is open |
| `agentRules`, `agentFeedback` (exp.), `agentUpgrade` (exp.) ([agentRules](https://nextjs.org/docs/app/api-reference/config/next-config-js/agentRules), [agentFeedback](https://nextjs.org/docs/app/api-reference/config/next-config-js/agentFeedback), [agentUpgrade](https://nextjs.org/docs/app/api-reference/config/next-config-js/agentUpgrade)) | AI-agent docs (`AGENTS.md`), feedback and upgrade nudges | ambiguous | Not in the map |
| `distDir` ([distDir](https://nextjs.org/docs/app/api-reference/config/next-config-js/distDir)) | Build output directory | ambiguous | Output layout is open (CLI ticket) |
| `mdxRs` (exp.) ([mdxRs](https://nextjs.org/docs/app/api-reference/config/next-config-js/mdxRs)) | Rust MDX compiler | ambiguous | Tied to MDX (§1) |
| `images` ([images](https://nextjs.org/docs/app/api-reference/config/next-config-js/images)) | `next/image` loader config | out of scope | Map Out of scope |
| `reactStrictMode`, `reactCompiler`, `turbopackRustReactCompiler`, `taint`, `reactMaxHeadersLength` ([reactCompiler](https://nextjs.org/docs/app/api-reference/config/next-config-js/reactCompiler), [taint](https://nextjs.org/docs/app/api-reference/config/next-config-js/taint), [reactMaxHeadersLength](https://nextjs.org/docs/app/api-reference/config/next-config-js/reactMaxHeadersLength)) | React-runtime/compiler options | out of scope (N/A) | No React; RSX + own reactivity |
| `webpack`, `turbopack*` (chunking, FS cache, GC, memory eviction, lazy imports, local PostCSS, plugin runtime, ignoreIssue) ([turbopack](https://nextjs.org/docs/app/api-reference/config/next-config-js/turbopack), [webpack](https://nextjs.org/docs/app/api-reference/config/next-config-js/webpack)) | JS bundler configuration | out of scope (N/A) | cargo + wasm toolchain |
| `transpilePackages`, `serverExternalPackages`, `optimizePackageImports`, `urlImports` ([transpilePackages](https://nextjs.org/docs/app/api-reference/config/next-config-js/transpilePackages), [serverExternalPackages](https://nextjs.org/docs/app/api-reference/config/next-config-js/serverExternalPackages)) | npm dependency handling | out of scope (N/A) | Crates, not npm |
| `typescript`, `useTypeScriptCli`, ESLint plugin ([typescript](https://nextjs.org/docs/app/api-reference/config/next-config-js/typescript), [eslint](https://nextjs.org/docs/app/api-reference/config/eslint)) | TS type-check and lint during build | out of scope (N/A) | rustc/clippy |
| `productionBrowserSourceMaps`, `enablePrerenderSourceMaps`, `outputHashSalt` | JS source maps and hash salting | out of scope (N/A) | JS build artifacts; WASM equivalents not decided |
| `pageExtensions` ([pageExtensions](https://nextjs.org/docs/app/api-reference/config/next-config-js/pageExtensions)) | Which file extensions count as routes | out of scope (N/A) | Routes are `.rs` files |
| `appDir`, `exportPathMap` (legacy) ([appDir](https://nextjs.org/docs/app/api-reference/config/next-config-js/appDir), [exportPathMap](https://nextjs.org/docs/app/api-reference/config/next-config-js/exportPathMap)) | Legacy toggles | out of scope (N/A) | Legacy/Pages-era |
| `serverComponentsHmrCache` (exp.) ([serverComponentsHmrCache](https://nextjs.org/docs/app/api-reference/config/next-config-js/serverComponentsHmrCache)) | Caches fetches across HMR | out of scope | Map Out of scope: no HMR/fast refresh |

## 11. CLI

| Item | What it does | Class | Reason |
|---|---|---|---|
| `next dev` / `next build` / `next start` ([next CLI](https://nextjs.org/docs/app/api-reference/cli/next)) | Dev server, production build, production server | v0.1 | `cargo next dev\|build\|start` |
| `create-next-app` ([create-next-app](https://nextjs.org/docs/app/api-reference/cli/create-next-app)) | Scaffold a new app (Cache Components on by default since 16.4) | v0.1 | `cargo next new` + starter templates |
| `next build --debug-prerender`, `next info`, `next telemetry`, `next typegen`, `next upgrade [--agent]`, `next analyze` ([next CLI](https://nextjs.org/docs/app/api-reference/cli/next)) | Debugging, diagnostics, type generation, upgrades, bundle analysis | ambiguous | Not in the map's CLI list |
| Fast Refresh / HMR ([16.2 Turbopack](https://nextjs.org/blog/next-16-2-turbopack)) | State-preserving hot updates (Server Fast Refresh since 16.2) | out of scope | Map Out of scope |

## Ambiguous items (all, for the human decision pass)

Grouped by area. Each needs an in, out or later call.

- **Routing:** `global-error`, `global-not-found`, `forbidden`/`unauthorized` files and functions + `authInterrupts`, `template`, `[[...slug]]`, `_private` folders, `src/`, parallel routes `@slot` + `default`, intercepting routes, `useSelectedLayoutSegment(s)`, `next/root-params`, `catchError`.
- **Segment config:** `dynamicParams`, `runtime`, `preferredRegion`, `maxDuration`, `ensureStatic`, `instant`, segment `prefetch`, and the legacy `dynamic`/`revalidate`/`fetchCache`.
- **Caching/rendering:** `'use cache: private'`, `'use cache: remote'`, `refresh()`, ISR-with-shell, `connection()`, `io()`, `prefetch()`/`navigation()`, Partial Prefetching, `<Activity>` state preservation, `after()`, `draftMode()`, legacy `fetch`/`unstable_cache`/`unstable_noStore`, static `GET` route handlers.
- **Actions/proxy:** `serverActions` config, `useActionState`/`useOptimistic` equivalents, `waitUntil`, the proxy runtime, `skipProxyUrlNormalize`/`skipTrailingSlashRedirect`, `proxyClientMaxBodySize`, proxy test helpers, `userAgent()`.
- **Metadata:** streaming metadata/`htmlLimitedBots`, generated robots/sitemap/manifest, `generateSitemaps`, generated icons/OG images + `ImageResponse`, `generateImageMetadata`.
- **Client navigation:** `<Link prefetch>`, `onNavigate`, `transitionTypes`/View Transitions, `useLinkStatus`, `useRouter`, `usePathname`, `useSearchParams`, `useParams`, `useOffline`, `useReportWebVitals`, `<Form>`, `<Script>`.
- **Instrumentation/MDX:** `instrumentation`, `instrumentation-client`, `mdx-components`/`mdxRs`.
- **Config:** `partialPrefetching`, `cacheLife` profiles config, `cacheMaxMemorySize`, `expireTime`, `staleTimes`, `prefetchInlining`, `basePath`, `assetPrefix`, `trailingSlash`, `redirects`, `rewrites`, `headers`, `output: export`, `output: standalone`, `deploymentId`/`generateBuildId`, `supportsImmutableAssets`, env/`.env`, HTTP knobs (`compress` etc.), `crossOrigin`, `cssChunking`/`inlineCss`, `sassOptions`, dev-server knobs, `instrumentationClientInject`/`webVitalsAttribution`, testing API + `@next/playwright`, `agent*` options, `distDir`.
- **CLI:** `next info`/`typegen`/`upgrade`/`analyze`/`--debug-prerender` equivalents.

## Notes and caveats

- **Docs inconsistency:** the route segment config index still lists `dynamicParams`, but its version history and the `dynamicParams` page both say it is unavailable under Cache Components ([index](https://nextjs.org/docs/app/api-reference/file-conventions/route-segment-config), [dynamicParams](https://nextjs.org/docs/app/api-reference/file-conventions/route-segment-config/dynamicParams)).
- **Direction of travel:** Next says Cache Components + Partial Prefetching "will become the default in Next.js 17", and the `cacheComponents`/`partialPrefetching` flags will be removed ([16.4 blog](https://nextjs.org/blog/next-16-4), [cacheComponents](https://nextjs.org/docs/app/api-reference/config/next-config-js/cacheComponents)). A next.rs parity target should probably track that model rather than the previous one. That is an observation, not a decision.
- **Cache Components requires the Node.js runtime** and rejects any `runtime` export ([cacheComponents](https://nextjs.org/docs/app/api-reference/config/next-config-js/cacheComponents)). This is relevant to next.rs's Workers adapter and PPR plans.
- **Not inventoried:** React APIs that Next re-exports or relies on (`use`, `useActionState`, `<Activity>`, `<ViewTransition>`). They appear only where Next documents them. Pages Router APIs were also skipped. Next 16.5 is in RC and may add items soon after this snapshot.
