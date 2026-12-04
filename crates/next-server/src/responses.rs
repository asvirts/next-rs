//! The framework's built-in responses: documents, the 404, 403, 401 and 500
//! pages, redirects and 405.

use http::{Response, StatusCode, header};
use next_view::Html;

use crate::{Body, Redirect};

/// The methods a page answers.
pub(crate) const PAGE_METHODS: &str = "GET, HEAD";

/// Keeps search engines from indexing a page that answers with it.
pub(crate) const NOINDEX: &str = next_view::stream::NOINDEX;

/// Whether a page that answers `status` shows an outcome's Route file
/// (not_found.rs, forbidden.rs or unauthorized.rs) rather than real content,
/// so it's marked [`NOINDEX`].
pub(crate) fn is_outcome_page(status: StatusCode) -> bool {
    [
        StatusCode::NOT_FOUND,
        StatusCode::FORBIDDEN,
        StatusCode::UNAUTHORIZED,
    ]
    .contains(&status)
}

/// A complete HTML document.
pub(crate) fn document(status: StatusCode, html: String) -> Response<Body> {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .body(Body::full(html))
        .expect("static response parts are valid")
}

/// A document whose body streams: its Shell, then each Suspense boundary's
/// content as it finishes. It tells proxies such as nginx not to buffer it,
/// so each chunk reaches the browser when it's sent.
pub(crate) fn streamed_document(status: StatusCode, body: Body) -> Response<Body> {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .header("x-accel-buffering", "no")
        .body(body)
        .expect("static response parts are valid")
}

/// A bare `status`, with no body, as a route handler's URL gets for
/// NotFound, Forbidden or Unauthorized from middleware.
pub(crate) fn status(status: StatusCode) -> Response<Body> {
    Response::builder()
        .status(status)
        .body(Body::empty())
        .expect("a status makes a valid response")
}

/// The built-in 404, which an unmatched URL gets when the app has no root
/// not_found.rs to render inside its root layout.
pub(crate) fn not_found() -> Response<Body> {
    document(StatusCode::NOT_FOUND, not_found_document().into_string())
}

/// The built-in 404 document, which an unmatched URL and NotFound no
/// not_found.rs caught both get. It's standalone rather than wrapped in the
/// app's layouts, so it works even when a layout is what's broken. Like every
/// not-found page, it's marked `noindex`.
pub(crate) fn not_found_document() -> Html {
    outcome_document(StatusCode::NOT_FOUND, "This page could not be found")
}

/// The built-in 403 document, for Forbidden no forbidden.rs caught. Like the
/// built-in 404, it's standalone and marked `noindex`.
pub(crate) fn forbidden_document() -> Html {
    outcome_document(StatusCode::FORBIDDEN, "This page could not be accessed")
}

/// The built-in 401 document, for Unauthorized no unauthorized.rs caught.
/// Like the built-in 404, it's standalone and marked `noindex`.
pub(crate) fn unauthorized_document() -> Html {
    outcome_document(
        StatusCode::UNAUTHORIZED,
        "You're not authorized to access this page",
    )
}

/// A built-in outcome page in Next's form: `status` as its heading and
/// `message` under it, marked `noindex`.
fn outcome_document(status: StatusCode, message: &str) -> Html {
    let status = status.as_str();
    let mut out = Html::new();
    out.raw("<!DOCTYPE html><html><head><title>");
    out.text(&format!("{status}: {message}"));
    out.raw("</title>");
    out.raw(NOINDEX);
    out.raw("</head><body><h1>");
    out.text(status);
    out.raw("</h1><p>");
    out.text(&format!("{message}."));
    out.raw("</p></body></html>");
    out
}

/// The start of the built-in 500 document, up to its message.
const SERVER_ERROR_START: &str = "<!DOCTYPE html><html><head><title>500: Internal Server Error</title></head>\
     <body><h1>500</h1>";

/// The built-in 500 document as dev and tests see it: the full error.
pub(crate) fn server_error_with_message(message: &str) -> Html {
    let mut out = Html::new();
    out.raw(SERVER_ERROR_START);
    out.raw("<p>Internal Server Error.</p><pre id=\"__next_error\">");
    out.text(message);
    out.raw("</pre></body></html>");
    out
}

/// The built-in 500 document as production serves it: only the digest the
/// full error is logged under, in Next's words.
pub(crate) fn server_error_with_digest(digest: &str) -> Html {
    let mut out = Html::new();
    out.raw(SERVER_ERROR_START);
    out.raw(
        "<p>Application error: a server-side exception has occurred \
         (see the server logs for more information).</p><p>Digest: ",
    );
    out.text(digest);
    out.raw("</p></body></html>");
    out
}

/// A 308 to `location`, which must be a path on this site.
pub(crate) fn permanent_redirect(location: &str) -> Response<Body> {
    redirect(StatusCode::PERMANENT_REDIRECT, location)
}

/// The response for a [`Redirect`] a page returned: a 307, or a 308 when
/// it's permanent, to its encoded URL.
pub(crate) fn redirect_to(target: &Redirect) -> Response<Body> {
    let status = if target.is_permanent() {
        StatusCode::PERMANENT_REDIRECT
    } else {
        StatusCode::TEMPORARY_REDIRECT
    };
    redirect(status, &target.location().to_string())
}

/// A redirect to `location`, which must be a URL on this site.
fn redirect(status: StatusCode, location: &str) -> Response<Body> {
    Response::builder()
        .status(status)
        .header(header::LOCATION, location)
        .body(Body::empty())
        .expect("a location built from a valid URI or an Href is a valid header")
}

/// A 405 for a method a page doesn't answer.
pub(crate) fn method_not_allowed() -> Response<Body> {
    Response::builder()
        .status(StatusCode::METHOD_NOT_ALLOWED)
        .header(header::ALLOW, PAGE_METHODS)
        .body(Body::empty())
        .expect("static response parts are valid")
}
