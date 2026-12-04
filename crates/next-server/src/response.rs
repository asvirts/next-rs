//! [`IntoResponse`]: what a route handler returns, and [`Json`].

use http::{Response, StatusCode, header};
use serde::Serialize;

use crate::Body;

/// What a route handler returns: anything that converts into a response.
///
/// It's implemented for an `http::Response` whose body converts into a
/// [`Body`], for [`Json`], for a `String` or `&'static str` (sent as
/// `text/plain`), for a bare `StatusCode` (with an empty body), and for
/// `(StatusCode, R)`, which answers `R` with that status. A handler that can
/// fail returns `next::Result` of any of them.
///
/// ```ignore
/// pub async fn get() -> (StatusCode, next::Json<Vec<Post>>) {
///     (StatusCode::CREATED, next::Json(posts().await))
/// }
/// ```
pub trait IntoResponse {
    /// The response.
    fn into_response(self) -> Response<Body>;
}

impl<B: Into<Body>> IntoResponse for Response<B> {
    fn into_response(self) -> Response<Body> {
        self.map(Into::into)
    }
}

impl IntoResponse for String {
    fn into_response(self) -> Response<Body> {
        text(self.into())
    }
}

impl IntoResponse for &'static str {
    fn into_response(self) -> Response<Body> {
        text(self.into())
    }
}

impl IntoResponse for StatusCode {
    fn into_response(self) -> Response<Body> {
        let mut res = Response::new(Body::empty());
        *res.status_mut() = self;
        res
    }
}

impl<R: IntoResponse> IntoResponse for (StatusCode, R) {
    fn into_response(self) -> Response<Body> {
        let (status, inner) = self;
        let mut res = inner.into_response();
        *res.status_mut() = status;
        res
    }
}

/// A 200 with `body` as `text/plain`, as Next's `new Response("…")` sends
/// a string.
fn text(body: Body) -> Response<Body> {
    Response::builder()
        .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .body(body)
        .expect("static response parts are valid")
}

/// A value sent as JSON, with `content-type: application/json`: Next's
/// `Response.json(..)`. Return it from a route handler:
///
/// ```ignore
/// #[derive(serde::Serialize)]
/// pub struct Status { ok: bool }
///
/// pub async fn get() -> next::Json<Status> {
///     next::Json(Status { ok: true })
/// }
/// ```
///
/// A value that fails to serialize answers 500, as a handler's own failure
/// does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Json<T>(pub T);

impl<T: Serialize> IntoResponse for Json<T> {
    fn into_response(self) -> Response<Body> {
        match serde_json::to_vec(&self.0) {
            Ok(json) => Response::builder()
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json))
                .expect("static response parts are valid"),
            Err(error) => crate::handler::failure(&error.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_status_and_a_response_keep_the_responses_headers() {
        let res = (StatusCode::CREATED, Json([1, 2])).into_response();
        assert_eq!(res.status(), StatusCode::CREATED);
        assert_eq!(res.headers()[header::CONTENT_TYPE], "application/json");

        let res = StatusCode::NO_CONTENT.into_response();
        assert_eq!(res.status(), StatusCode::NO_CONTENT);
        assert!(res.headers().is_empty());
    }
}
