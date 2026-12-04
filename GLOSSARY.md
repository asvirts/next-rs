# next.rs

A Next.js-style full-stack web framework in which apps are written entirely in Rust.

## Language

### Components

**Server component**:
A component that renders only on the server and is never shipped to the browser. Route files and async components are server components.
_Avoid_: RSC, static component

**Shared component**:
A component that can render both in a server component and inside an island. It reaches the browser only as part of an island that renders it.
_Avoid_: Client component, universal component

**Island**:
A component marked `#[client]` that is server-rendered and then hydrated in the browser as WASM. Its props cross from server to client.
_Avoid_: Client component, hydrated component, widget

**Props builder**:
The builder `#[component]` generates for a component's props, which `rsx!` fills from the attributes written on the component. Its type records which props have been set, so leaving out a required prop is a compile error that names it.
_Avoid_: Props struct, constructor, props object

### Reactivity

**Signal**:
A copyable handle to a piece of an island's state. Reading it inside a reactive scope subscribes that scope to its changes.
_Avoid_: State hook, atom, observable

**Action**:
An island's handle on a server action: it carries the call's pending state and its latest result.
_Avoid_: Mutation, async hook

**List row**:
The markup a `for` loop renders for one item of a list. It follows its item, updates in place when the item changes, and keeps its DOM and local state until the item leaves the list.
_Avoid_: Item view, child, cell

**Key**:
The value that ties a List row to its item, so the row follows the item when the list is reordered. Without a key, rows belong to positions instead.
_Avoid_: ID, index

### Hosting

**Adapter**:
The part of next.rs that runs an app on one deployment target: Vercel, Cloudflare Workers or a self-hosted server.
_Avoid_: Runtime, target, preset

**Platform**:
The set of Capabilities an Adapter hands the app for the host it runs on.
_Avoid_: Environment, host, runtime

**Capability**:
One host service the Platform provides: time, static files, environment variables and secrets, the data cache, the response cache, or work that continues after the response.
_Avoid_: Binding, service, provider

**Test Platform**:
The Platform an app's tests run on: a clock the test moves forward by hand, caches that start empty and can be inspected, the test environment's variables, and background work that finishes before a response is handed back.
_Avoid_: Mock platform, fake host, test harness

### Routing

**Route**:
The typed name of one page in the app, with the values of its dynamic segments. Links, redirects and revalidation point at a Route, never at a raw path.
_Avoid_: Path, URL, page

**Segment**:
One folder under `app/`, and the part of the URL it matches. A **dynamic segment** (`[slug]`) matches any one part; a **catch-all segment** (`[...rest]`) matches one or more, or zero or more when optional (`[[...rest]]`).
_Avoid_: Path part, slug folder

**Route group**:
A folder in parentheses, such as `(shop)`, that organizes route files without adding to the URL.
_Avoid_: Group folder, layout group

**Private folder**:
A folder whose name starts with `_`, such as `_lib`. It and everything inside it are left out of routing, so it can hold any files, even ones named like route files.
_Avoid_: Hidden folder, ignored folder, underscore folder

**Route file**:
A file under `app/` whose name the framework gives meaning to: a page, layout, loading state, error boundary, not-found, forbidden or unauthorized boundary, or route handler.
_Avoid_: Special file, convention file

**Route handler**:
A route file that answers HTTP requests for its segment with a raw response instead of a page.
_Avoid_: API route, endpoint

**Middleware**:
The app's one function that sees each request before it is routed, for the paths it matches. It can let the request through, rewrite it to another page, redirect it, or answer it itself, and it runs before cached pages too. A request it lets through or rewrites carries on the request headers, cookies and typed values it added, and the response gets the response headers and cookies it set.
_Avoid_: Proxy, interceptor, filter

**Request kind**:
What a request is for, as middleware reads it with `req.kind()`: a whole document, a soft navigation, a prefetch, a server action, or a route handler. It is worked out from the URL as it was sent, so a middleware rewrite doesn't change it.
_Avoid_: Request type, request mode

**NotFound**:
The outcome a page, layout or component returns, as `Err(next::not_found())`, `Err(NotFound.into())` or through `?`, when what was asked for doesn't exist. The nearest Not-found boundary renders its not-found page with a 404, or the framework's built-in 404 when none applies, as for a URL no page matches, and nothing is logged.
_Avoid_: 404 error, missing page

**Forbidden**:
The outcome a page, layout or component returns, as `Err(next::forbidden())`, `Err(Forbidden.into())` or through `?`, when the visitor is known but may not see what they asked for. Like NotFound, it goes past Error boundaries to the nearest `forbidden.rs`, which renders inside the layouts above it with a 403 and `noindex`, or to the framework's built-in 403, and nothing is logged.
_Avoid_: 403 error, access denied, permission error

**Unauthorized**:
The outcome a page, layout or component returns, as `Err(next::unauthorized())`, `Err(Unauthorized.into())` or through `?`, when the visitor has to sign in first. Like NotFound, it goes past Error boundaries to the nearest `unauthorized.rs`, which renders inside the layouts above it with a 401 and `noindex`, or to the framework's built-in 401, and nothing is logged.
_Avoid_: 401 error, unauthenticated, login required

**Redirect**:
The outcome a page, layout or component returns, as `Err(next::redirect(Route::About))`, `Err(Redirect::to(Route::About).into())` or through `?`, to send the visitor to another Route instead: a 307, or a 308 from `next::permanent_redirect` or `Redirect::permanent`. Like NotFound it is returned as an error but isn't a failure.
_Avoid_: Redirect error, raw redirect

**Request read**:
A call that reads the request being answered: `next::search_params()`, `next::cookies()`, `next::headers()`, `next::request_ext::<T>()` or `next::connection()`. It sees the request as Middleware passed it on. It is async, works in any page, layout, component, `metadata` export or Route handler, and returns `Err(NoRequestContext)` outside a request. Only a Route handler can also set and delete cookies through `next::cookies()`; anywhere else that returns an error. Every one goes through the same hook, so that a prerender can treat it as making its region dynamic and say where it was called (ADR-0014).
_Avoid_: Request API, dynamic API, request accessor

### Rendering

**Shell**:
The part of a page sent first. On a prerendered page it is everything outside its Dynamic boundaries; otherwise it is everything outside the first Suspense boundaries. The response status and headers are fixed when the shell is sent.
_Avoid_: Initial chunk, static shell, skeleton

**Suspense boundary**:
A region of a page that is sent with a fallback while its content is still loading, then filled in later in the same response.
_Avoid_: Loading boundary, hole

**Dynamic boundary**:
A Suspense boundary whose content can't be known before a request arrives, because it reads the request or uncached data. It is left out of the prerendered shell and rendered for each request.
_Avoid_: Hole, dynamic hole, postponed boundary

**Error boundary**:
The region a segment's `error.rs` replaces when anything inside it fails: the segment's page and everything below it, but not the segment's own layout, whose failures go to the Error boundary above. Its error page renders inside the layouts above it. The one in the root segment is the root Error boundary. A failure no Error boundary catches, including the root layout's own, goes to `app/global_error.rs`, which replaces the root layout and renders the whole document.
_Avoid_: Catch block, error page

**Not-found boundary**:
The region a segment's `not_found.rs` replaces when anything inside it returns NotFound: the segment's page and everything below it, but not the segment's own layout, whose NotFound goes to the Not-found boundary above. It sits inside the segment's loading boundary, and its not-found page renders inside the layouts above it, marked `noindex`. A URL no page matches renders `app/not_found.rs` inside `app/layout.rs` when both exist.
_Avoid_: 404 page, not-found handler

**Late outcome**:
A NotFound, Forbidden, Unauthorized, Redirect or failure that Suspense content returns after the Shell was sent, when the status can no longer change. The nearest boundary that handles it replaces its region in the browser, marked `noindex` for NotFound, Forbidden and Unauthorized; one no boundary handles replaces the contents of `body` with `app/global_error.rs` or a built-in page, and a Redirect sends the browser to its target, with or without JS.
_Avoid_: Streaming error, late error

**Metadata**:
What a layout's or page's optional `metadata` export returns for the document's `<head>`: title, description, robots, canonical URL, Open Graph and Twitter tags. A page's layouts and the page are merged from the root down, a layout's title template filling in the titles below it, and the Shell waits for all of them.
_Avoid_: Head, SEO tags, meta tags

**Soft navigation**:
Moving to another page of the app without a full page load: only the parts of the page below the layouts the two pages share are replaced, and islands in those layouts keep their state.
_Avoid_: Client-side navigation, SPA navigation

**Prefetch**:
Fetching a page's shell before the user navigates to it, so the soft navigation can show something at once.
_Avoid_: Preload, preview

**Router cache**:
The browser's store of soft-navigation responses and prefetched shells, reused for later navigations to the same page until they go stale.
_Avoid_: Client cache, prefetch cache

**Kept page**:
A page the user navigated away from that stays in memory with its islands still running, so Back or Forward can restore it exactly as it was.
_Avoid_: Snapshot, frozen page, bfcache entry

**Slot**:
Server-rendered content passed into an island as its children. The island can place, show and hide it, but never re-render it.
_Avoid_: Donut, hole, portal

### Styling

**App stylesheet**:
The one stylesheet every page of the app links: its global CSS, Tailwind's output, and all of its CSS Modules.
_Avoid_: Bundle, global CSS, main.css

**CSS Module**:
A stylesheet whose class names belong to the file that defines them. They're renamed at build time so they can't clash, and Rust code refers to them by typed names. An inline `style!{}` block is a CSS Module too.
_Avoid_: Scoped CSS, styled component, CSS-in-Rust

### Caching

**Cache entry**:
A stored result that many requests can share until it is revalidated or expires: the value of a cached function, the HTML of a cached component, or a prerendered page or shell.
_Avoid_: Cached value, cache item

**Tag**:
A name attached to Cache entries so they can be revalidated together. An entry built from other entries carries their tags too.
_Avoid_: Cache key, label

**Prerender**:
Rendering a page, or its shell, ahead of the requests that will be served it: at build time, or on the first request for that URL.
_Avoid_: SSG, static render, build-time render

**Revalidate**:
To mark Cache entries out of date. Other visitors keep getting the old result while a fresh one is made, but the request that revalidated sees the fresh result at once.
_Avoid_: Purge, invalidate, bust

### Server actions

**Server action**:
A function that runs only on the server and can be called from a form or an island. Every server action can be reached by any client, so it checks for itself whether the caller may do what it asks.
_Avoid_: Server function, RPC, endpoint

**Action ID**:
The stable name a client uses to call a server action. It stays the same across deploys as long as the function keeps its name and place.
_Avoid_: Action hash, action key

### Building

**Server build**:
The compilation of the app crate that serves requests: natively for Vercel and self-hosting, or as wasm32 for Cloudflare Workers. Plain `cargo check` and `cargo test` see this build.
_Avoid_: Backend build, SSR build

**Islands build**:
The compilation of the app crate for the browser, under `--cfg next_islands`. It leaves out route files and server-only code, and produces the one WASM bundle that hydrates every island.
_Avoid_: Client build, frontend build, WASM build

**Build ID**:
The content hash of the islands bundle and the app stylesheet. It changes whenever anything the browser runs or links to changes, so an open tab can tell that a deploy has left it behind.
_Avoid_: Deployment ID, version, release

### Tooling

**App config**:
The settings that shape how the framework builds and serves one app: which Adapter it deploys to, its URL rules, its cache lifetimes and its client router timings. They are fixed when the app is built.
_Avoid_: next.config, settings, options

**Agent feedback**:
A report about a problem with next.rs itself that a coding agent drafts while working on an app. `cargo next feedback` turns it into a prefilled GitHub issue, which a human reviews and submits.
_Avoid_: Telemetry, crash report, auto-report

**Error overlay**:
The page `cargo next dev` shows instead of the app while the app can't be served: the compiler's errors when a build fails, or the exit status and last output of a server that crashed. A tab showing it reloads by itself once a later build serves.
_Avoid_: Error page, red screen, error boundary

**Dev endpoints**:
The paths under `/_next/dev/` that `cargo next dev` answers itself instead of the app: the dev script every page loads (`/_next/dev/client.js`) and the stream of reload events it listens to (`/_next/dev/events`).
_Avoid_: HMR, hot reload socket, dev API
