//! The request pipeline: the trailing-slash redirect, `public/` files, page
//! routing, the methods a page answers, and the built-in 404 and 500.

use http::{Method, Response, StatusCode, Uri};
use next_view::{Children, Html, Render, View as _, ViewFn};

use crate::outcome::{self, Outcome};
use crate::{App, Body, Files, Mode, failure, public, responses};

/// The script `cargo next dev` serves, which reloads the page when the app is
/// rebuilt. Only documents from the dev entry load it.
const DEV_SCRIPT: &str = r#"<script src="/_next/dev/client.js"></script>"#;

/// A page the router matched, not yet rendered. The generated
/// `__next_app()` builds one from a `Route`, with the page's layouts.
pub struct Page {
    render: Box<dyn FnOnce(&mut Render) -> Children + Send>,
}

impl Page {
    /// A page that `render` starts on a [`Render`]: the page first, then each
    /// layout from the innermost out, each given the `Children` the one
    /// before returned. It returns the root layout's. Every part runs
    /// concurrently from the moment it starts.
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
async fn render(page: Page, mode: Mode) -> Response<Body> {
    let mut parts = Render::new();
    let root = (page.render)(&mut parts);
    let mut out = parts
        .finish(ViewFn(move |out: &mut Html| {
            out.raw("<!DOCTYPE html>");
            root.render(out);
        }))
        .await;
    // A page, layout or component that returned `Err` failed the whole page.
    let status = match out.take_failure() {
        None => StatusCode::OK,
        // Unless it returned NotFound or a Redirect (ADR-0006).
        Some(error) => match outcome::of(error) {
            Outcome::Redirect(target) => return responses::redirect_to(&target),
            Outcome::NotFound => {
                out = responses::not_found_document();
                StatusCode::NOT_FOUND
            }
            Outcome::Failure(error) => {
                out = failure::server_error(&error, mode);
                StatusCode::INTERNAL_SERVER_ERROR
            }
        },
    };
    // The dev script reloads an error page too, once the fix is built.
    if mode == Mode::Development {
        out.insert_at_body_end(DEV_SCRIPT);
    }
    responses::document(status, out.into_string())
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
