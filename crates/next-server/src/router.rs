//! The request pipeline: `base_path`, the trailing-slash redirect, `public/`
//! files, middleware, routing to pages and route handlers, the methods a page answers, the app's
//! 404 for unmatched URLs, and the built-in 404 and 500.

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};

use bytes::Bytes;
use http::{Method, Response, StatusCode, Uri};
use next_view::{AnyView, Children, Chunk, Error, Html, Pending, Render, View, ViewFn, stream};
use tracing::Instrument;

use crate::body::Chunks;
use crate::context::{self, RequestContext, WithContext};
use crate::handler::{self, Request, RouteHandler};
use crate::instrumentation::RouteType;
use crate::middleware::{self, Action, MiddlewareFuture};
use crate::outcome::{self, BoundaryOutcome, Outcome};
use crate::parts::Parts;
use crate::{App, Body, Files, Mode, dev, failure, metadata, public, responses};

/// What the router matched a URL to: a page or a route handler, matched
/// together in Next's order. The generated matcher returns one.
#[derive(Debug)]
pub enum Matched {
    /// A page, which renders a document.
    Page(Page),
    /// A route handler, which answers raw HTTP.
    RouteHandler(RouteHandler),
}

impl Matched {
    /// The pattern of the route matched, such as `/blog/[slug]`.
    pub(crate) fn route(&self) -> &'static str {
        match self {
            Matched::Page(page) => page.route,
            Matched::RouteHandler(handler) => handler.route(),
        }
    }
}

/// The route a request is for when no page or route handler matches its
/// URL, as Next names it.
pub(crate) const NOT_FOUND_ROUTE: &str = "/_not-found";

/// The pattern of the route `matched` is, or [`NOT_FOUND_ROUTE`].
pub(crate) fn route_of(matched: Option<&Matched>) -> &'static str {
    matched.map_or(NOT_FOUND_ROUTE, Matched::route)
}

/// A page the router matched, not yet rendered. The generated
/// `__next_app()` builds one from a `Route`, with the page's layouts.
pub struct Page {
    render: Box<dyn FnOnce(&mut Parts) -> Children + Send>,
    route: &'static str,
}

impl Page {
    /// A page that `render` starts on [`Parts`]: the page first, then
    /// each Segment's boundaries and layout from the innermost out,
    /// each given the `Children` the one before returned. It returns the root
    /// layout's. Every part runs concurrently from the moment it starts.
    pub fn new(render: impl FnOnce(&mut Parts) -> Children + Send + 'static) -> Self {
        Self {
            render: Box::new(render),
            route: "",
        }
    }

    /// This page with the pattern of its route, as its folders spell it,
    /// such as `/blog/[slug]`: what its spans and `on_request_error` report.
    /// The generated `__next_app()` passes it.
    #[doc(hidden)]
    pub fn with_route(mut self, route: &'static str) -> Self {
        self.route = route;
        self
    }
}

impl std::fmt::Debug for Page {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Page").finish_non_exhaustive()
    }
}

/// Answers one request, in Next's order: the built-in 404 for a path outside
/// `base_path`, then the trailing-slash 308, then the `public/` files (Next's filesystem step), then `matched`, the page or
/// route handler its URL matched, then the app's 404 (the root not_found.rs
/// inside the root layout) or the built-in one, with the app's middleware
/// between the files and routing. A HEAD gets the response a GET would, without the body.
pub(crate) async fn handle(
    app: &App,
    files: &dyn Files,
    mode: Mode,
    req: Request,
    matched: Option<Matched>,
) -> Response<Body> {
    let method = req.method().clone();
    let uri = req.uri().clone();
    let mut res = respond(app, files, mode, &method, &uri, req, matched).await;
    if method == Method::HEAD {
        *res.body_mut() = Body::empty();
    }
    res
}

async fn respond(
    app: &App,
    files: &dyn Files,
    mode: Mode,
    method: &Method,
    uri: &Uri,
    req: Request,
    matched: Option<Matched>,
) -> Response<Body> {
    let config = app.config();
    // Everything the app serves lives under `base_path`; the steps below
    // see the path below it, as `MATCHER` and `public/` are written.
    let Some(path) = config.below_base_path(uri.path()) else {
        return responses::not_found();
    };
    if let Some(location) = trailing_slash_redirect(uri, path, config.trailing_slash) {
        return responses::permanent_redirect(&location);
    }
    // With `trailing_slash`, a file without a `.` in its name is asked for
    // with a slash after it.
    let file = match path.strip_suffix('/') {
        Some(file) if config.trailing_slash && !file.is_empty() => file,
        _ => path,
    };
    if let Some(res) = public::serve(files, file).await {
        // Files answer only GET and HEAD, as in Next; no page or route
        // handler can share a file's URL (the build checks).
        return if method == Method::GET || method == Method::HEAD {
            res
        } else {
            responses::method_not_allowed()
        };
    }
    match app.middleware().filter(|m| m.runs_on(path)) {
        Some(middleware) => run_middleware(app, middleware.call, mode, method, req, matched).await,
        None => route(app, mode, method, req, matched, None).await,
    }
}

/// Runs the app's middleware, `call`, on the request, then does what it
/// decided: routes the request on, as it is or rewritten to another URL,
/// redirects it, or sends the response it made. A request it routes on
/// carries the request headers, cookies and typed values it passed on, and
/// the response, or its redirect, the response headers and cookies.
///
/// An error it returns is the URL's, as though its page had returned it:
/// NotFound, Forbidden and Unauthorized render the page's boundary page for
/// it (the root not_found.rs for a URL no page matches, a bare status for a
/// route handler's URL), and a Redirect redirects. Any other error is a
/// failure: global_error.rs or the built-in 500 renders it, and it's logged.
async fn run_middleware(
    app: &App,
    call: fn(crate::RequestHead) -> MiddlewareFuture,
    mode: Mode,
    method: &Method,
    req: Request,
    matched: Option<Matched>,
) -> Response<Body> {
    let span = tracing::info_span!(target: "next", "middleware", next.route = context::route());
    let decided = match call((*req).clone()).instrument(span).await {
        Ok(decided) => decided,
        Err(error) => {
            let instead = match outcome::of(error) {
                Outcome::Redirect(target) => return responses::redirect_to(&target),
                Outcome::NotFound => BoundaryOutcome::NotFound,
                Outcome::Forbidden => BoundaryOutcome::Forbidden,
                Outcome::Unauthorized => BoundaryOutcome::Unauthorized,
                Outcome::Failure(error) => {
                    return middleware_failed(error, app.global_error(), mode).await;
                }
            };
            return route(app, mode, method, req, matched, Some(instead)).await;
        }
    };
    let (action, downstream) = match decided.into_parts() {
        Ok(parts) => parts,
        Err(error) => return middleware_failed(error, app.global_error(), mode).await,
    };
    let (uri, matched) = match action {
        Action::Respond(mut res) => {
            // A response that a failure made, such as a `Json` that didn't
            // serialize, is middleware's failure.
            if let Some(error) = failure::take_unreported(&mut res) {
                failure::tell_app(&error, RouteType::Middleware).await;
            }
            return res;
        }
        Action::Redirect { target, permanent } => {
            return match middleware::redirect(&target, permanent) {
                Ok(mut res) => {
                    downstream.finish(&mut res);
                    res
                }
                Err(error) => middleware_failed(error, app.global_error(), mode).await,
            };
        }
        Action::Next => (None, matched),
        Action::Rewrite(target) => match middleware::rewritten(req.uri(), &target) {
            // The request goes on as though it had been sent to `uri`, but
            // keeps its kind, and the browser's URL stays as it was.
            Ok(uri) => {
                let matched = app.find(uri.path());
                (Some(uri), matched)
            }
            Err(error) => return middleware_failed(error, app.global_error(), mode).await,
        },
    };
    // The page or route handler sees the request as middleware passed it on,
    // in `req` and in the Request reads.
    let mut head = downstream.head((*req).clone());
    if let Some(uri) = uri {
        head = head.with_uri(uri);
    }
    let req = req.with_head(head.clone());
    let ctx = context::current().expect("middleware runs inside a request");
    let ctx = Arc::new(ctx.with_head(head, route_of(matched.as_ref())));
    let mut res = WithContext::new(ctx, route(app, mode, method, req, matched, None)).await;
    downstream.finish(&mut res);
    res
}

/// Routes the request to `matched`, the page or route handler its URL
/// matched, or to the app's 404 (the root not_found.rs inside the root
/// layout) or the built-in one.
///
/// With `instead`, middleware returned NotFound, Forbidden or Unauthorized
/// for the URL: the page's boundaries render it in place of the page, which
/// never runs, whatever the method, and a route handler's URL gets a bare
/// status.
async fn route(
    app: &App,
    mode: Mode,
    method: &Method,
    req: Request,
    matched: Option<Matched>,
    instead: Option<BoundaryOutcome>,
) -> Response<Body> {
    let route = context::route();
    if let Some(ctx) = context::current() {
        ctx.span.record("http.route", route);
    }
    let page = match matched {
        Some(Matched::Page(page)) => page,
        Some(Matched::RouteHandler(handler)) => {
            return match instead {
                Some(instead) => responses::status(instead.status()),
                None => {
                    let span =
                        tracing::info_span!(target: "next", "route_handler", next.route = route);
                    handler::respond(handler, req).instrument(span).await
                }
            };
        }
        // Whatever the method, as in Next: there's no page to answer it.
        None => {
            return match (app.unmatched(), instead) {
                (Some(page), instead) => {
                    let span = tracing::info_span!(target: "next", "render", next.route = route);
                    render(page, instead, app.global_error(), mode)
                        .instrument(span)
                        .await
                }
                (None, None) => responses::not_found(),
                (None, Some(instead)) => {
                    let (status, out) = built_in(instead.outcome(), mode).await;
                    finish(status, out, Pending::default(), app.global_error(), mode)
                }
            };
        }
    };
    // Server actions will claim POST to the page's URL later (ADR-0007).
    if instead.is_none() && method != Method::GET && method != Method::HEAD {
        return responses::method_not_allowed();
    }
    let span = tracing::info_span!(target: "next", "render", next.route = route);
    render(page, instead, app.global_error(), mode)
        .instrument(span)
        .await
}

/// The response for `error`, which middleware failed with: global_error.rs
/// renders it as the whole document, or the built-in 500 does, without one
/// or if it fails too. Either way it's logged and given to the app's
/// `on_request_error`.
async fn middleware_failed(
    error: Error,
    global_error: Option<fn(Error) -> AnyView>,
    mode: Mode,
) -> Response<Body> {
    let Some(render_global_error) = global_error else {
        let (error, digest) =
            failure::report(error, RouteType::Middleware, "middleware failed").await;
        let out = failure::server_error_document(&error, &digest, mode);
        return finish(
            StatusCode::INTERNAL_SERVER_ERROR,
            out,
            Pending::default(),
            global_error,
            mode,
        );
    };
    let (error, _) = failure::report(
        error,
        RouteType::Middleware,
        "middleware failed; global_error.rs renders it",
    )
    .await;
    let (mut out, pending) = document(Render::new(), render_global_error(error)).await;
    let (status, out, pending) = match out.take_failure() {
        None => (StatusCode::INTERNAL_SERVER_ERROR, out, pending),
        // Its own failure goes on, as an error.rs's does.
        Some(error) => match outcome::of(error) {
            Outcome::Redirect(target) => return responses::redirect_to(&target),
            outcome => {
                let (status, out) = built_in(outcome, mode).await;
                (status, out, Pending::default())
            }
        },
    };
    finish(status, out, pending, global_error, mode)
}

/// Renders the page inside its layouts, or, with `instead`, its boundaries'
/// page for what middleware returned in place of it. They all run
/// concurrently inside this one future, with no spawning, and the document
/// comes out in order.
/// So do their `metadata` exports, and the Shell's head carries the tags
/// for the metadata of what it shows.
///
/// The response is committed once the Shell is ready: everything outside the
/// Suspense boundaries whose content hasn't finished, with each boundary in
/// it that caught something showing its Route file: an Error boundary's
/// error.rs makes it a 500, and a not-found, forbidden or unauthorized
/// boundary's Route file a 404, 403 or 401 marked `noindex`. NotFound,
/// Forbidden or Unauthorized no such boundary caught gets the built-in 404,
/// 403 or 401. A failure no Error boundary caught replaces the whole document with
/// `global_error`, the app's global_error.rs, or the built-in 500. If no
/// boundary is pending, the whole document is one chunk. Otherwise the Shell
/// goes first, with those boundaries' fallbacks, and the body renders the
/// rest as it's polled, sending each boundary's content as it finishes, and
/// each Late outcome as it happens (see [`Streamed`]).
async fn render(
    page: Page,
    instead: Option<BoundaryOutcome>,
    global_error: Option<fn(Error) -> AnyView>,
    mode: Mode,
) -> Response<Body> {
    let mut parts = Parts::instead(instead);
    let root = (page.render)(&mut parts);
    let (parts, metadata) = parts.into_parts();
    let (mut out, pending) = document(parts, root).await;
    // A page, layout or component that returned `Err` outside a pending
    // boundary, and that no boundary caught, failed the whole page.
    let (status, out, pending) = match out.take_failure() {
        // A boundary in the Shell that caught something shows its Route file
        // inside the layouts above it, with that boundary's status.
        None => {
            let status = out.caught_status().map_or(StatusCode::OK, |status| {
                StatusCode::from_u16(status).expect("boundaries have valid statuses")
            });
            // The metadata of the layouts and page the Shell shows, as the
            // boundaries in it left them; a boundary's not-found, forbidden
            // or unauthorized page is marked `noindex`.
            let noindex = responses::is_outcome_page(status);
            out.insert_at_head_end(&metadata::head(metadata.in_shell(), noindex));
            (status, out, pending)
        }
        Some(error) => match uncaught(error, global_error, mode).await {
            Ok(document) => document,
            Err(redirect) => return redirect,
        },
    };
    finish(status, out, pending, global_error, mode)
}

/// The response for a document whose Shell is `out`, with `pending`, the
/// boundaries still rendering, to stream in after it.
fn finish(
    status: StatusCode,
    mut out: Html,
    pending: Pending,
    global_error: Option<fn(Error) -> AnyView>,
    mode: Mode,
) -> Response<Body> {
    let ctx = context::current().expect("a document renders inside a request");
    // Under `base_path`, as everything the app serves is.
    let dev_script = || {
        let base_path = ctx.request.as_ref().map_or("", |req| req.base_path());
        dev::script_tag(base_path)
    };
    if pending.is_empty() {
        // The dev script reloads an error page too, once the fix is built.
        if mode == Mode::Development {
            out.insert_at_body_end(&dev_script());
        }
        return responses::document(status, out.into_string());
    }
    // The Shell goes up to the root layout's `</body>`, with the swap
    // function at its end, and the dev script and closing tags go last.
    let (mut shell, mut tail) = out.split_at_body_end();
    shell.push_str(stream::SWAP_SCRIPT);
    if mode == Mode::Development {
        tail.insert_str(0, &dev_script());
    }
    responses::streamed_document(
        status,
        Body::stream(Streamed {
            ctx,
            // The render's span, which stays open while the rest renders.
            span: tracing::Span::current(),
            shell: Some(shell),
            pending,
            global_error,
            mode,
            replacing_body: None,
            tail: Some(tail),
        }),
    )
}

/// Renders `root`, a whole document, on `parts`, and waits for its Shell.
async fn document(parts: Render, root: impl View + Send + 'static) -> (Html, Pending) {
    parts
        .finish(ViewFn(move |out: &mut Html| {
            out.raw("<!DOCTYPE html>");
            root.render(out);
        }))
        .await
        .into_parts()
}

/// The document for an `error` no Error boundary caught, and its status, or
/// the redirect it asked for.
///
/// NotFound, Forbidden, Unauthorized and a Redirect are the framework's
/// (ADR-0006). A failure goes to
/// `global_error`, the app's global_error.rs, which replaces the root layout,
/// so it renders as the whole document. Without one, or if it fails too, the
/// failure gets the built-in 500. Each failure is logged and given to the
/// app's `on_request_error`.
async fn uncaught(
    error: Error,
    global_error: Option<fn(Error) -> AnyView>,
    mode: Mode,
) -> Result<(StatusCode, Html, Pending), Response<Body>> {
    let outcome = match (outcome::of(error), global_error) {
        (Outcome::Failure(error), Some(global_error)) => {
            let (error, _) =
                failure::report(error, RouteType::Render, "global_error.rs caught a failure").await;
            let (mut out, pending) = document(Render::new(), global_error(error)).await;
            match out.take_failure() {
                None => return Ok((StatusCode::INTERNAL_SERVER_ERROR, out, pending)),
                // Its own failure goes on, as an error.rs's does.
                Some(error) => outcome::of(error),
            }
        }
        (outcome, _) => outcome,
    };
    match outcome {
        Outcome::Redirect(target) => Err(responses::redirect_to(&target)),
        outcome => {
            let (status, out) = built_in(outcome, mode).await;
            Ok((status, out, Pending::default()))
        }
    }
}

/// The framework's built-in document for `outcome`, which isn't a Redirect,
/// and its status. A failure is a render's: it's logged and given to the
/// app's `on_request_error` first.
async fn built_in(outcome: Outcome, mode: Mode) -> (StatusCode, Html) {
    match outcome {
        Outcome::Failure(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            failure::server_error(error, mode).await,
        ),
        outcome => built_in_outcome(outcome),
    }
}

/// The framework's built-in document for `outcome`, which is NotFound,
/// Forbidden or Unauthorized, and its status.
fn built_in_outcome(outcome: Outcome) -> (StatusCode, Html) {
    match outcome {
        Outcome::NotFound => (StatusCode::NOT_FOUND, responses::not_found_document()),
        Outcome::Forbidden => (StatusCode::FORBIDDEN, responses::forbidden_document()),
        Outcome::Unauthorized => (StatusCode::UNAUTHORIZED, responses::unauthorized_document()),
        Outcome::Failure(_) | Outcome::Redirect(_) => {
            unreachable!("a failure or a Redirect has no built-in outcome document")
        }
    }
}

/// A streamed document's body: the Shell, each pending boundary's content as
/// it finishes, then the end of the document. The request context is
/// installed while the boundaries render, as it was for the request future,
/// and so is the render's span.
///
/// The status went with the Shell, so a Late outcome is sent as a chunk the
/// browser applies. One a boundary caught replaces that boundary's region,
/// marked `noindex` for NotFound, Forbidden and Unauthorized. One that
/// reaches the root replaces the contents of `body`, keeping the head:
/// `global_error`'s page for a failure, or the built-in 404, 403, 401 or 500.
/// A Redirect sends the browser to its target. Either way, nothing else is
/// left to come but the end of the document. A failure is logged and given
/// to the app's `on_request_error` before its page is sent.
struct Streamed {
    ctx: Arc<RequestContext>,
    span: tracing::Span,
    shell: Option<String>,
    pending: Pending,
    global_error: Option<fn(Error) -> AnyView>,
    mode: Mode,
    /// The document replacing the body after a Late failure reached the
    /// root: global_error.rs's, or the built-in 500. In a mutex only so that
    /// the body is `Sync`.
    replacing_body: Option<Mutex<BoxFuture<(Html, Pending)>>>,
    tail: Option<String>,
}

type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send>>;

impl Chunks for Streamed {
    fn poll_chunk(&mut self, cx: &mut Context<'_>) -> Poll<Option<Bytes>> {
        if let Some(shell) = self.shell.take() {
            return Poll::Ready(Some(shell.into()));
        }
        let _context = context::enter(&self.ctx);
        let span = self.span.clone();
        let _span = span.enter();
        loop {
            if let Some(document) = &mut self.replacing_body {
                let document = document.get_mut().unwrap_or_else(|e| e.into_inner());
                let (mut out, pending) = std::task::ready!(document.as_mut().poll(cx));
                self.replacing_body = None;
                let chunk = match out.take_failure() {
                    None => {
                        // Its own Suspense boundaries stream in after it.
                        self.pending = pending;
                        body_chunk(false, out)
                    }
                    // Its own failure goes on, as before the commit: to the
                    // built-in 500.
                    Some(error) => match outcome::of(error) {
                        Outcome::Failure(error) => {
                            self.replace_body(error, None);
                            continue;
                        }
                        outcome => self.uncaught(outcome),
                    },
                };
                return Poll::Ready(Some(chunk.into()));
            }
            let chunk = match std::task::ready!(self.pending.poll_next(cx)) {
                None => return Poll::Ready(self.tail.take().map(Into::into)),
                Some(Chunk::Content { id, html }) => stream::content_chunk(id, html.as_str()),
                Some(Chunk::Caught { id, status, html }) => {
                    let status =
                        StatusCode::from_u16(status).expect("boundaries have valid statuses");
                    stream::region_chunk(id, responses::is_outcome_page(status), html.as_str())
                }
                Some(Chunk::Uncaught(error)) => match outcome::of(error) {
                    Outcome::Failure(error) => {
                        self.replace_body(error, self.global_error);
                        continue;
                    }
                    outcome => self.uncaught(outcome),
                },
            };
            return Poll::Ready(Some(chunk.into()));
        }
    }
}

impl Streamed {
    /// Starts the document that replaces the body for `error`, a Late
    /// failure that reached the root: `global_error`'s page, or the built-in
    /// 500 without one. The failure is logged and given to the app's
    /// `on_request_error` first.
    fn replace_body(&mut self, error: Error, global_error: Option<fn(Error) -> AnyView>) {
        self.pending = Pending::default();
        let mode = self.mode;
        self.replacing_body = Some(Mutex::new(Box::pin(async move {
            match global_error {
                Some(global_error) => {
                    let (error, _) = failure::report(
                        error,
                        RouteType::Render,
                        "global_error.rs caught a failure",
                    )
                    .await;
                    document(Render::new(), global_error(error)).await
                }
                None => (failure::server_error(error, mode).await, Pending::default()),
            }
        })));
    }

    /// The chunk for a Late `outcome`, which isn't a failure, that reached
    /// the root: a Redirect's, or the built-in document's body in place of
    /// the page's.
    fn uncaught(&mut self, outcome: Outcome) -> String {
        self.pending = Pending::default();
        match outcome {
            Outcome::Redirect(target) => stream::redirect_chunk(&target.location().to_string()),
            outcome => {
                let (status, out) = built_in_outcome(outcome);
                body_chunk(responses::is_outcome_page(status), out)
            }
        }
    }
}

/// The chunk that puts the contents of `document`'s `body` in place of the
/// page's.
fn body_chunk(noindex: bool, document: Html) -> String {
    let document = document.into_string();
    let body = stream::body_contents(&document).unwrap_or(&document);
    stream::body_chunk(noindex, body)
}

/// Where the trailing-slash redirect sends a request, keeping its query, as
/// Next's does. With `trailing_slash` off, a path that ends in `/` goes to
/// the path without it. With it on, a path that doesn't end in `/` goes to
/// the path with one, unless its last segment has a `.`, which names a
/// file, so a file's path with a `/` goes to the path without it. Paths
/// under `/.well-known/` are left alone then, as Next leaves them. `None`
/// for `/` and for paths already in shape.
///
/// `below` is the path below `base_path`, which `/.well-known/` is checked
/// against. The redirect keeps `base_path`, so `/docs/` goes to `/docs`
/// and, with `trailing_slash` on, `/docs` to `/docs/`.
fn trailing_slash_redirect(uri: &Uri, below: &str, trailing_slash: bool) -> Option<String> {
    let path = uri.path();
    if path == "/" {
        return None;
    }
    let slashed = path.ends_with('/');
    let trimmed = path.trim_end_matches('/');
    let target = if !trailing_slash {
        slashed.then_some(trimmed)?.to_owned()
    } else if below == "/.well-known" || below.starts_with("/.well-known/") {
        return None;
    } else if trimmed
        .rsplit('/')
        .next()
        .is_some_and(|last| last.contains('.'))
    {
        slashed.then_some(trimmed)?.to_owned()
    } else {
        (!slashed).then(|| format!("{path}/"))?
    };
    // Collapse leading slashes (and backslashes, which browsers read as
    // slashes) so `//evil.example/` can't become a protocol-relative
    // redirect to another host.
    let mut location = format!("/{}", target.trim_start_matches(['/', '\\']));
    if let Some(query) = uri.query() {
        location.push('?');
        location.push_str(query);
    }
    Some(location)
}

#[cfg(test)]
mod tests {
    use super::trailing_slash_redirect;

    fn redirect(path: &str, trailing_slash: bool) -> Option<String> {
        trailing_slash_redirect(&path.parse().unwrap(), path, trailing_slash)
    }

    /// The redirect for `path` with `base_path = "/docs"`.
    fn redirect_under_docs(path: &str, trailing_slash: bool) -> Option<String> {
        let below = path.strip_prefix("/docs").unwrap();
        let below = if below.is_empty() { "/" } else { below };
        trailing_slash_redirect(&path.parse().unwrap(), below, trailing_slash)
    }

    #[test]
    fn under_a_base_path_the_redirect_keeps_it() {
        assert_eq!(
            redirect_under_docs("/docs/", false).as_deref(),
            Some("/docs")
        );
        assert_eq!(redirect_under_docs("/docs", false), None);
        assert_eq!(
            redirect_under_docs("/docs", true).as_deref(),
            Some("/docs/")
        );
        assert_eq!(redirect_under_docs("/docs/", true), None);
        assert_eq!(
            redirect_under_docs("/docs/a?q=1", true).as_deref(),
            Some("/docs/a/?q=1")
        );
        assert_eq!(redirect_under_docs("/docs/.well-known/x", true), None);
    }

    #[test]
    fn without_trailing_slash_a_slash_is_removed() {
        assert_eq!(redirect("/about/", false).as_deref(), Some("/about"));
        assert_eq!(redirect("/a/b//?q=1", false).as_deref(), Some("/a/b?q=1"));
        assert_eq!(
            redirect("//evil.example/", false).as_deref(),
            Some("/evil.example")
        );
        assert_eq!(
            redirect("/.well-known/x/", false).as_deref(),
            Some("/.well-known/x")
        );
        assert_eq!(redirect("/about", false), None);
        assert_eq!(redirect("/", false), None);
    }

    #[test]
    fn with_trailing_slash_a_slash_is_added_except_to_files() {
        assert_eq!(redirect("/about", true).as_deref(), Some("/about/"));
        assert_eq!(redirect("/a/b?q=1", true).as_deref(), Some("/a/b/?q=1"));
        assert_eq!(redirect("//evil", true).as_deref(), Some("/evil/"));
        assert_eq!(redirect("/about/", true), None);
        assert_eq!(redirect("/", true), None);
        assert_eq!(redirect("/file.txt", true), None);
        assert_eq!(redirect("/file.txt/", true).as_deref(), Some("/file.txt"));
        assert_eq!(redirect("/.well-known/x", true), None);
        assert_eq!(redirect("/.well-known/x/", true), None);
        assert_eq!(redirect("/.well-known", true), None);
    }
}
