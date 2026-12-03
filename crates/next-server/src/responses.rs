//! The framework's built-in responses: documents, the 404 page, redirects
//! and 405.

use http::{Response, StatusCode, header};

use crate::Body;

/// The methods a page answers.
pub(crate) const PAGE_METHODS: &str = "GET, HEAD";

/// A complete HTML document.
pub(crate) fn document(status: StatusCode, html: String) -> Response<Body> {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .body(Body::full(html))
        .expect("static response parts are valid")
}

/// The built-in 404 document. It's standalone rather than wrapped in the app's
/// layouts, so it works even when a layout is what's broken.
pub(crate) fn not_found() -> Response<Body> {
    document(
        StatusCode::NOT_FOUND,
        "<!DOCTYPE html><html><head><title>404: This page could not be found</title></head>\
         <body><h1>404</h1><p>This page could not be found.</p></body></html>"
            .to_owned(),
    )
}

/// A 308 to `location`, which must be a path on this site.
pub(crate) fn permanent_redirect(location: &str) -> Response<Body> {
    Response::builder()
        .status(StatusCode::PERMANENT_REDIRECT)
        .header(header::LOCATION, location)
        .body(Body::empty())
        .expect("a location built from a valid URI is a valid header")
}

/// A 405 for a method a page doesn't answer.
pub(crate) fn method_not_allowed() -> Response<Body> {
    Response::builder()
        .status(StatusCode::METHOD_NOT_ALLOWED)
        .header(header::ALLOW, PAGE_METHODS)
        .body(Body::empty())
        .expect("static response parts are valid")
}
