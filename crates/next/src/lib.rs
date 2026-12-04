//! next.rs: a Next.js-style full-stack web framework for apps written
//! entirely in Rust.
//!
//! An app is one library crate. Its pages and layouts live in `app/`, its
//! build.rs calls `next_build::routes()`, and its lib.rs calls
//! [`app!`](crate::app!):
//!
//! ```ignore
//! // app/page.rs
//! use next::{rsx, View};
//!
//! pub fn page() -> impl View {
//!     rsx! { h1 { "Hello from next.rs" } }
//! }
//! ```
//!
//! A page, layout or component that can fail returns
//! [`next::Result<impl View>`](Result) and uses `?` on any
//! `std::error::Error`. An `Err` goes to the nearest Error boundary: the
//! `error.rs` of the Segment it failed in, or of a Segment above it. That
//! exports `pub fn error(error: &next::Error) -> impl View` (sync or async,
//! and it may hold the error across an `.await`), which renders in place of
//! the Segment's page and everything below it, inside the layouts above, and
//! the response is a 500. As in Next, a Segment's error.rs sits inside its
//! own layout, so a failing layout goes to the error.rs above it. It can
//! [`downcast_ref`](Error::downcast_ref) to the app's own error types, and
//! `{error}` shows the full error in dev and tests and only a digest in
//! production, with the full error logged next to it.
//!
//! A failure no error.rs catches, including a root layout's own, goes to
//! `app/global_error.rs`, the last resort. It exports
//! `pub fn global_error(error: &next::Error) -> impl View` (sync or async)
//! and replaces the root layout, so its view writes its own `html` and
//! `body`, and the response is a 500. NotFound, Forbidden, Unauthorized and a
//! Redirect never reach it. An app without one, or whose global_error.rs
//! fails too, gets the framework's built-in 500.
//!
//! A page, layout or component that returns [`NotFound`] (or
//! [`not_found()`], as in `.ok_or_else(next::not_found)?`) goes to the nearest
//! not-found boundary: the `not_found.rs` of its Segment or a Segment above
//! it. That exports `pub fn not_found() -> impl View` (sync or async), which
//! renders in place of the Segment's page and everything below it, inside
//! the layouts above, with a 404 and `<meta name="robots" content="noindex">`
//! in `head`. As with error.rs, a Segment's not_found.rs sits inside its own
//! layout, so NotFound from a layout goes to the not_found.rs above it. A URL
//! no page matches renders `app/not_found.rs` inside `app/layout.rs` when
//! both exist. Otherwise, and for NotFound no not_found.rs catches, the
//! framework answers with its built-in 404, also marked `noindex`.
//!
//! [`Forbidden`] ([`forbidden()`]) and [`Unauthorized`] ([`unauthorized()`])
//! work the same way, through `forbidden.rs` and `unauthorized.rs`, which
//! export `pub fn forbidden() -> impl View` and
//! `pub fn unauthorized() -> impl View`, with a 403 and a 401. Without one
//! above, the framework answers with its built-in 403 or 401, also marked
//! `noindex`. None of the three is a failure: error.rs and global_error.rs
//! never see them, and nothing is logged. [`redirect()`] and
//! [`permanent_redirect()`] send the visitor to a `Route` with a 307 or a
//! 308, as [`Redirect`] does.
//!
//! Pages, layouts and `#[component]`s can be `async fn`s that `.await` data.
//! Every layout, the page and every async component in a request run
//! concurrently inside the one request future, and the document is still
//! written in order. Wrap a slow part in a [`Suspense`] to send the rest of
//! the page first and stream that part in when it's ready.
//!
//! A `loading.rs` gives a whole Segment a loading state. It exports
//! `pub fn loading() -> impl View` (sync or async), which shows in place of
//! the Segment's page, and everything below it, until they have finished. As
//! in Next, it renders inside the Segment's own layout, so the layouts above
//! and in the Segment are sent at once around it.
//!
//! Any page, layout, component or `metadata` export can read the request
//! it is answering, without being handed it: [`search_params()`] gives the
//! URL's decoded query, [`cookies()`] the cookies, [`headers()`] the headers,
//! read-only, [`request_ext()`] a typed value middleware handed on, and
//! [`connection()`] reads nothing but says the code renders for each
//! request. Each is async and returns `Err(NoRequestContext)` outside a
//! request.
//!
//! A `route.rs` in any Segment answers raw HTTP instead of rendering a page,
//! as Next's `route.ts` does. It exports lowercase methods, each optional:
//! `get`, `head`, `post`, `put`, `patch`, `delete` and `options`. Each takes
//! nothing, a [`Request`], or a `Request` and the Segment's `Params`, may be
//! an `async fn`, and returns anything [`IntoResponse`]: an
//! `http::Response`, a [`Json`], a `String`, a `&'static str`, a
//! `StatusCode`, a `(StatusCode, _)`, or `next::Result` of one of them.
//!
//! ```ignore
//! // app/api/posts/[id]/route.rs
//! use super::Params;
//!
//! pub async fn get(req: next::Request, params: Params) -> next::Result<next::Json<Post>> {
//!     let post = find_post(&params.id).await.ok_or_else(next::not_found)?;
//!     Ok(next::Json(post))
//! }
//! ```
//!
//! A method route.rs doesn't export answers 405 with `Allow`, `HEAD` falls
//! back to `get` without the body, and `OPTIONS` answers 204 with `Allow`
//! unless route.rs exports `options`. NotFound, Forbidden and Unauthorized
//! answer an empty 404, 403 and 401, a Redirect its 307 or 308, and any
//! other error a `text/plain` 500, with the full error in dev and only its
//! digest in production. A Segment has a page or a route handler, never
//! both; handlers and pages are matched together, the more specific URL
//! first, and handlers need no root layout.
//!
//! A route handler can also set cookies, as Next's can:
//! `next::cookies().await?.set(("theme", "dark"))?` and
//! `next::cookies().await?.delete("session")?` become `Set-Cookie` headers
//! on its response, after any it sets itself, or on its Redirect, and reads
//! that follow in the request see them. Anywhere else they return an error,
//! since the response has started by then.
//!
//! A `middleware.rs` beside `app/` sees each request before it's routed, as
//! Next's middleware does. It exports `pub fn middleware(req: RequestHead)`,
//! which may be an `async fn`, returning a [`Middleware`] or
//! `next::Result<Middleware>`: [`Middleware::next()`] lets the request
//! through, [`Middleware::rewrite`] shows another page at the same URL,
//! [`Middleware::redirect`] sends the visitor elsewhere with a 307 (or a 308
//! with `.permanent()`), and [`Middleware::respond`] answers the request
//! itself. An optional `pub const MATCHER: &[&str]` limits it to the paths
//! its patterns match, in Next's syntax (`/dashboard/:path*`); without one it
//! runs on every request but `public/` files and `/_next/…`. build.rs checks
//! every pattern against the app's pages and route handlers. With
//! `base_path = "/docs"` in `next.toml`, patterns and `req.path()` are below
//! it, while every `Route` is written with it, so a redirect to a `Route`
//! stays under `/docs`.
//!
//! ```ignore
//! // middleware.rs
//! use next::{Middleware, RequestHead};
//!
//! use crate::Route;
//!
//! pub const MATCHER: &[&str] = &["/dashboard/:path*"];
//!
//! pub fn middleware(req: RequestHead) -> Middleware {
//!     if req.cookies().has("session") {
//!         Middleware::next()
//!     } else {
//!         Middleware::redirect(Route::Login)
//!     }
//! }
//! ```
//!
//! `Middleware::next()` and `Middleware::rewrite(..)` pass things on to the
//! page or route handler that answers:
//! [`.request_header(..)`](Middleware::request_header) sets a header that
//! [`headers()`] and `req.headers()` see, [`.cookie(..)`](Middleware::cookie)
//! sets a cookie that [`cookies()`] sees and the response sends,
//! [`.response_header(..)`](Middleware::response_header) adds a header to the
//! response, a streamed document's included, and [`.with(..)`](Middleware::with)
//! hands on a typed value, such as the signed-in user, which
//! `next::request_ext::<User>().await?` reads. A `Middleware::redirect(..)`
//! takes response headers and cookies too.
//!
//! NotFound, Forbidden or Unauthorized from middleware renders the URL's
//! not-found, forbidden or unauthorized page with its status, a Redirect
//! redirects, and any other error is a 500 through global_error.rs. It runs
//! inside the request, so [`env`] and the request reads work, and
//! [`RequestHead::kind`] says what the request is for. A test calls
//! `middleware` directly and asks what it decided with
//! [`Middleware::outcome`], [`Middleware::redirect_target`],
//! [`Middleware::rewrite_target`], [`Middleware::request_headers`],
//! [`Middleware::response_headers`], [`Middleware::cookies`] and
//! [`Middleware::extension`].
//!
//! An `instrumentation.rs` beside `app/` hooks the app into its tracing, as
//! Next's `instrumentation.ts` does. Both exports are optional. `init`, sync
//! or async, returning `()` or `next::Result<()>`, runs once before the
//! server takes requests, with the Platform installed: it installs the
//! app's `tracing` subscriber or exporter, and the server exits if it fails.
//! Without one, the server logs to stderr. `on_request_error(error: &Error,
//! req: &RequestHead, ctx: &ErrorContext)`, sync or async, is given every
//! failure in a render, a `metadata` export, a route handler or middleware,
//! once, with the route's pattern, what failed and the digest the response
//! shows; never NotFound, Forbidden, Unauthorized or a Redirect. An async
//! one runs to completion inside the request.
//!
//! ```ignore
//! // instrumentation.rs
//! use next::instrumentation::ErrorContext;
//! use next::{Error, RequestHead};
//!
//! pub fn init() {
//!     tracing_subscriber::fmt().json().init();
//! }
//!
//! pub async fn on_request_error(error: &Error, req: &RequestHead, ctx: &ErrorContext) {
//!     tracker::report(error, req.path(), &ctx.route_path, &ctx.digest).await;
//! }
//! ```
//!
//! The framework's `tracing` spans, with target `next`, follow
//! OpenTelemetry's HTTP conventions: `request`, with
//! `http.request.method`, `url.path`, `http.route` and
//! `http.response.status_code`, open until its body has been sent, and
//! inside it `middleware`, `render` and `route_handler`, each with
//! `next.route`, the route's pattern.
//!
//! A layout.rs or page.rs may also export `metadata`, which returns the
//! page's [`Metadata`]: its title, description, robots, canonical URL, Open
//! Graph and Twitter tags. It's `pub fn metadata() -> Metadata` or
//! `pub fn metadata(params: Params) -> Metadata`, sync or async, returning
//! `next::Result<Metadata>` if it can fail. The layouts' and the page's
//! metadata merge from the root down, as in Next: a layout's title template,
//! such as `Title::template("%s | Acme", "Acme")`, fills in the titles of the
//! Segments below it. Every `metadata` runs concurrently with the page and
//! its layouts, and the Shell waits for all of them, so NotFound from one is
//! a real 404, a Redirect a real redirect, and a failure goes to the
//! Segment's error.rs as if the page had failed. The framework writes
//! `<meta charset>`, the viewport tag and the metadata's tags into the root
//! layout's `head`. Not-found, forbidden and unauthorized pages get the
//! metadata of the layouts around them, marked `noindex`, and error pages
//! that of the layouts around them.

#![warn(missing_docs)]

// `#[component]` expands to paths under `::next`.
extern crate self as next;

mod link;
mod suspense;

pub use link::Link;
pub use next_macros::{component, rsx};
/// The `cookie` crate, whose `SameSite` and `time` types a [`Cookie`] is
/// built with, so an app needn't depend on it itself.
pub use next_server::cookie;
/// The `http` crate, whose `Response`, `StatusCode` and header names a route
/// handler answers with, so an app needn't depend on it itself.
pub use next_server::http;
pub use next_server::{
    App, AppService, Body, Cookie, Cookies, ErrorContext, Forbidden, Headers, Href, IntoHref,
    IntoResponse, Json, Metadata, Middleware, Mode, NoRequestContext, NotFound, Platform, Query,
    QueryError, Redirect, Request, RequestHead, RequestKind, Unauthorized, connection, cookies,
    env, forbidden, headers, not_found, permanent_redirect, platform, redirect, request_ext,
    search_params, unauthorized,
};
pub use next_view::{AnyView, Children, Error, Result, View};
pub use suspense::Suspense;

/// [`Metadata`] and its parts: what a layout's or page's `metadata` export
/// returns.
pub mod metadata {
    pub use next_server::metadata::{
        Author, Image, Metadata, OpenGraph, Robots, Title, Twitter, TwitterCard,
    };
}

/// [`Middleware`] and what a test asks it: which [`Outcome`](middleware::Outcome)
/// it is, and the [`Target`](middleware::Target) of a rewrite or redirect.
pub mod middleware {
    pub use next_server::middleware::{Middleware, Outcome, Target};
}

/// What `instrumentation.rs`'s `on_request_error` is told about a failure:
/// the [`ErrorContext`](instrumentation::ErrorContext) and its
/// [`RouteType`](instrumentation::RouteType).
pub mod instrumentation {
    pub use next_server::instrumentation::{ErrorContext, RouteType};
}

/// The HTML writer and view types that `rsx!` expands to.
pub mod view {
    pub use next_view::*;
}

/// The server core: the Service, the Platform and its Capabilities. Adapters
/// and `next-test` use these; app code rarely needs them.
pub mod server {
    pub use next_server::*;
}

/// Includes the routes `next_build::routes()` generated from `app/`. Call it
/// once, in the app's lib.rs.
///
/// It declares a module for each `.rs` file under `app/`, the app's `Route`
/// enum with a variant per page, and the app's entry point, which the
/// Adapters' generated entry crates and `next_test::app!()` call.
#[macro_export]
macro_rules! app {
    () => {
        ::core::include!(::core::concat!(::core::env!("OUT_DIR"), "/next_routes.rs"));
    };
}
