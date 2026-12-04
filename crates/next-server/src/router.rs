//! The request pipeline: the trailing-slash redirect, `public/` files, page
//! routing, the methods a page answers, and the built-in 404 and 500.

use std::sync::Arc;
use std::task::{Context, Poll};

use bytes::Bytes;
use http::{Method, Response, StatusCode, Uri};
use next_view::{Children, Html, Pending, Render, View as _, ViewFn, stream};

use crate::body::Chunks;
use crate::context::{self, RequestContext};
use crate::outcome::{self, Outcome};
use crate::{App, Body, Files, Mode, dev, failure, public, responses};

/// A page the router matched, not yet rendered. The generated
/// `__next_app()` builds one from a `Route`, with the page's layouts.
pub struct Page {
    render: Box<dyn FnOnce(&mut Render) -> Children + Send>,
}

impl Page {
    /// A page that `render` starts on a [`Render`]: the page first, then
    /// each Segment's loading boundary and layout from the innermost out,
    /// each given the `Children` the one before returned. It returns the root
    /// layout's. Every part runs concurrently from the moment it starts.
    pub fn new(render: impl FnOnce(&mut Render) -> Children + Send + 'static) -> Self {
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
/// `public/` files (Next's filesystem step), then the pages, then the
/// built-in 404. Middleware slots in before the files later. A HEAD gets the
/// response a GET would, without the body.
pub(crate) async fn handle(
    app: &App,
    files: &dyn Files,
    mode: Mode,
    method: &Method,
    uri: &Uri,
) -> Response<Body> {
    let mut res = respond(app, files, mode, method, uri).await;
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
) -> Response<Body> {
    if let Some(location) = without_trailing_slash(uri) {
        return responses::permanent_redirect(&location);
    }
    // Files answer only GET and HEAD; other methods go on to the pages.
    if (method == Method::GET || method == Method::HEAD)
        && let Some(res) = public::serve(files, uri.path()).await
    {
        return res;
    }
    let Some(page) = app.find(uri.path()) else {
        return responses::not_found();
    };
    // Server actions will claim POST to the page's URL later (ADR-0007).
    if method != Method::GET && method != Method::HEAD {
        return responses::method_not_allowed();
    }
    render(page, mode).await
}

/// Renders the page inside its layouts. They all run concurrently inside
/// this one future, with no spawning, and the document comes out in order.
///
/// The response is committed once the Shell is ready: everything outside the
/// Suspense boundaries whose content hasn't finished, with each Error
/// boundary in it that caught a failure showing its error.rs, which makes it
/// a 500. If no boundary is pending, the whole document is one chunk. Otherwise the Shell goes first, with
/// those boundaries' fallbacks, and the body renders the rest as it's
/// polled, sending each boundary's content as it finishes.
async fn render(page: Page, mode: Mode) -> Response<Body> {
    let mut parts = Render::new();
    let root = (page.render)(&mut parts);
    let (mut out, pending) = parts
        .finish(ViewFn(move |out: &mut Html| {
            out.raw("<!DOCTYPE html>");
            root.render(out);
        }))
        .await
        .into_parts();
    // A page, layout or component that returned `Err` outside a pending
    // boundary, and that no Error boundary caught, failed the whole page.
    let (status, pending) = match out.take_failure() {
        // An Error boundary in the Shell that caught a failure shows its
        // error.rs inside the layouts above it, as a 500.
        None if out.caught_failure() => (StatusCode::INTERNAL_SERVER_ERROR, pending),
        None => (StatusCode::OK, pending),
        // Unless it returned NotFound or a Redirect (ADR-0006).
        Some(error) => match outcome::of(error) {
            Outcome::Redirect(target) => return responses::redirect_to(&target),
            Outcome::NotFound => {
                out = responses::not_found_document();
                (StatusCode::NOT_FOUND, Pending::default())
            }
            Outcome::Failure(error) => {
                out = failure::server_error(&error, mode);
                (StatusCode::INTERNAL_SERVER_ERROR, Pending::default())
            }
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
            tail: Some(tail),
        }),
    )
}

/// A streamed document's body: the Shell, each pending boundary's content as
/// it finishes, then the end of the document. The request context is
/// installed while the boundaries render, as it was for the request future.
struct Streamed {
    ctx: Arc<RequestContext>,
    shell: Option<String>,
    pending: Pending,
    tail: Option<String>,
}

impl Chunks for Streamed {
    fn poll_chunk(&mut self, cx: &mut Context<'_>) -> Poll<Option<Bytes>> {
        if let Some(shell) = self.shell.take() {
            return Poll::Ready(Some(shell.into()));
        }
        loop {
            let next = {
                let _context = context::enter(&self.ctx);
                std::task::ready!(self.pending.poll_next(cx))
            };
            let Some((id, mut content)) = next else {
                return Poll::Ready(self.tail.take().map(Into::into));
            };
            // The status is sent: a failed boundary keeps its fallback.
            if let Some(error) = content.take_failure() {
                failure::boundary_failed(error);
                continue;
            }
            let chunk = stream::content_chunk(id, content.as_str());
            return Poll::Ready(Some(chunk.into()));
        }
    }
}

/// Where a path that ends in `/` redirects to: the same path and query
/// without the trailing slashes. `None` for `/` and for paths without one.
fn without_trailing_slash(uri: &Uri) -> Option<String> {
    let path = uri.path();
    if path == "/" || !path.ends_with('/') {
        return None;
    }
    // Collapse leading slashes (and backslashes, which browsers read as
    // slashes) so `//evil.example/` can't become a protocol-relative
    // redirect to another host.
    let trimmed = path.trim_end_matches('/').trim_start_matches(['/', '\\']);
    let mut location = format!("/{trimmed}");
    if let Some(query) = uri.query() {
        location.push('?');
        location.push_str(query);
    }
    Some(location)
}
