//! The request pipeline: the trailing-slash redirect, `public/` files,
//! routing to pages and route handlers, the methods a page answers, the app's
//! 404 for unmatched URLs, and the built-in 404 and 500.

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};

use bytes::Bytes;
use http::{Method, Response, StatusCode, Uri};
use next_view::{AnyView, Children, Chunk, Error, Html, Pending, Render, View, ViewFn, stream};

use crate::body::Chunks;
use crate::context::{self, RequestContext};
use crate::handler::{self, Request, RouteHandler};
use crate::outcome::{self, Outcome};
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

/// A page the router matched, not yet rendered. The generated
/// `__next_app()` builds one from a `Route`, with the page's layouts.
pub struct Page {
    render: Box<dyn FnOnce(&mut Parts) -> Children + Send>,
}

impl Page {
    /// A page that `render` starts on [`Parts`]: the page first, then
    /// each Segment's boundaries and layout from the innermost out,
    /// each given the `Children` the one before returned. It returns the root
    /// layout's. Every part runs concurrently from the moment it starts.
    pub fn new(render: impl FnOnce(&mut Parts) -> Children + Send + 'static) -> Self {
        Self {
            render: Box::new(render),
        }
    }
}

impl std::fmt::Debug for Page {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Page").finish_non_exhaustive()
    }
}

/// Answers one request, in Next's order: the trailing-slash 308, then the
/// `public/` files (Next's filesystem step), then `matched`, the page or
/// route handler its URL matched, then the app's 404 (the root not_found.rs
/// inside the root layout) or the built-in one. Middleware slots in before
/// the files later. A HEAD gets the response a GET would, without the body.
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
    let trailing_slash = app.config().trailing_slash;
    if let Some(location) = trailing_slash_redirect(uri, trailing_slash) {
        return responses::permanent_redirect(&location);
    }
    // With `trailing_slash`, a file without a `.` in its name is asked for
    // with a slash after it.
    let file = match uri.path().strip_suffix('/') {
        Some(file) if trailing_slash && !file.is_empty() => file,
        _ => uri.path(),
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
    let page = match matched {
        Some(Matched::Page(page)) => page,
        Some(Matched::RouteHandler(handler)) => return handler::respond(handler, req).await,
        // Whatever the method, as in Next: there's no page to answer it.
        None => {
            return match app.unmatched() {
                Some(page) => render(page, app.global_error(), mode).await,
                None => responses::not_found(),
            };
        }
    };
    // Server actions will claim POST to the page's URL later (ADR-0007).
    if method != Method::GET && method != Method::HEAD {
        return responses::method_not_allowed();
    }
    render(page, app.global_error(), mode).await
}

/// Renders the page inside its layouts. They all run concurrently inside
/// this one future, with no spawning, and the document comes out in order.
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
    global_error: Option<fn(Error) -> AnyView>,
    mode: Mode,
) -> Response<Body> {
    let mut parts = Parts::new();
    let root = (page.render)(&mut parts);
    let (parts, metadata) = parts.into_parts();
    let (mut out, pending) = document(parts, root).await;
    // A page, layout or component that returned `Err` outside a pending
    // boundary, and that no boundary caught, failed the whole page.
    let (status, mut out, pending) = match out.take_failure() {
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
    if pending.is_empty() {
        // The dev script reloads an error page too, once the fix is built.
        if mode == Mode::Development {
            out.insert_at_body_end(&dev::script_tag());
        }
        return responses::document(status, out.into_string());
    }
    // The Shell goes up to the root layout's `</body>`, with the swap
    // function at its end, and the dev script and closing tags go last.
    let (mut shell, mut tail) = out.split_at_body_end();
    shell.push_str(stream::SWAP_SCRIPT);
    if mode == Mode::Development {
        tail.insert_str(0, &dev::script_tag());
    }
    let ctx = context::current().expect("a page renders inside a request");
    responses::streamed_document(
        status,
        Body::stream(Streamed {
            ctx,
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
/// failure gets the built-in 500.
async fn uncaught(
    error: Error,
    global_error: Option<fn(Error) -> AnyView>,
    mode: Mode,
) -> Result<(StatusCode, Html, Pending), Response<Body>> {
    let outcome = match (outcome::of(error), global_error) {
        (Outcome::Failure(error), Some(global_error)) => {
            failure::caught_by_global_error(&error);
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
            let (status, out) = built_in(outcome, mode);
            Ok((status, out, Pending::default()))
        }
    }
}

/// The framework's built-in document for `outcome`, which isn't a Redirect,
/// and its status.
fn built_in(outcome: Outcome, mode: Mode) -> (StatusCode, Html) {
    match outcome {
        Outcome::NotFound => (StatusCode::NOT_FOUND, responses::not_found_document()),
        Outcome::Forbidden => (StatusCode::FORBIDDEN, responses::forbidden_document()),
        Outcome::Unauthorized => (StatusCode::UNAUTHORIZED, responses::unauthorized_document()),
        Outcome::Failure(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            failure::server_error(&error, mode),
        ),
        Outcome::Redirect(_) => unreachable!("a Redirect has no document"),
    }
}

/// A streamed document's body: the Shell, each pending boundary's content as
/// it finishes, then the end of the document. The request context is
/// installed while the boundaries render, as it was for the request future.
///
/// The status went with the Shell, so a Late outcome is sent as a chunk the
/// browser applies. One a boundary caught replaces that boundary's region,
/// marked `noindex` for NotFound, Forbidden and Unauthorized. One that
/// reaches the root replaces the contents of `body`, keeping the head:
/// `global_error`'s page for a failure, or the built-in 404, 403, 401 or 500.
/// A Redirect sends the browser to its target. Either way, nothing else is
/// left to come but the end of the document.
struct Streamed {
    ctx: Arc<RequestContext>,
    shell: Option<String>,
    pending: Pending,
    global_error: Option<fn(Error) -> AnyView>,
    mode: Mode,
    /// global_error.rs's document, rendering after a Late failure reached
    /// the root. In a mutex only so that the body is `Sync`.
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
                    // Its own failure goes on, as before the commit.
                    Some(error) => self.uncaught(outcome::of(error)),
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
                Some(Chunk::Uncaught(error)) => {
                    let outcome = match (outcome::of(error), self.global_error) {
                        (Outcome::Failure(error), Some(global_error)) => {
                            failure::caught_by_global_error(&error);
                            self.replacing_body = Some(Mutex::new(Box::pin(document(
                                Render::new(),
                                global_error(error),
                            ))));
                            continue;
                        }
                        (outcome, _) => outcome,
                    };
                    self.uncaught(outcome)
                }
            };
            return Poll::Ready(Some(chunk.into()));
        }
    }
}

impl Streamed {
    /// The chunk for a Late `outcome` that reached the root and that
    /// global_error.rs doesn't render: a Redirect's, or the built-in
    /// document's body in place of the page's.
    fn uncaught(&mut self, outcome: Outcome) -> String {
        self.pending = Pending::default();
        match outcome {
            Outcome::Redirect(target) => stream::redirect_chunk(&target.location().to_string()),
            outcome => {
                let (status, out) = built_in(outcome, self.mode);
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
fn trailing_slash_redirect(uri: &Uri, trailing_slash: bool) -> Option<String> {
    let path = uri.path();
    if path == "/" {
        return None;
    }
    let slashed = path.ends_with('/');
    let trimmed = path.trim_end_matches('/');
    let target = if !trailing_slash {
        slashed.then_some(trimmed)?.to_owned()
    } else if path == "/.well-known" || path.starts_with("/.well-known/") {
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
        trailing_slash_redirect(&path.parse().unwrap(), trailing_slash)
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
