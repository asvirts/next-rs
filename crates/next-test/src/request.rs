//! Requests built for a test: send one through the app with
//! [`TestApp::request`](crate::TestApp::request), or build a
//! [`RequestHead`] to hand to `middleware` directly.
//!
//! ```ignore
//! let req = next_test::request::get("/")
//!     .cookie("session", "abc")
//!     .header("accept-language", "fr")
//!     .build();
//! let res = app.request(req).await;
//! ```

use std::fmt;

use bytes::Bytes;
use http::header::{CONTENT_TYPE, COOKIE};
use http::{HeaderName, HeaderValue, Method, Request};
use next_server::{Cookie, IntoPath, RequestHead, RequestKind};
use serde::Serialize;

/// A GET request for a path or a `Route`.
pub fn get(target: impl IntoPath) -> RequestBuilder {
    RequestBuilder::new(Method::GET, target)
}

/// A POST request for a path or a `Route`.
pub fn post(target: impl IntoPath) -> RequestBuilder {
    RequestBuilder::new(Method::POST, target)
}

/// A PUT request for a path or a `Route`.
pub fn put(target: impl IntoPath) -> RequestBuilder {
    RequestBuilder::new(Method::PUT, target)
}

/// A PATCH request for a path or a `Route`.
pub fn patch(target: impl IntoPath) -> RequestBuilder {
    RequestBuilder::new(Method::PATCH, target)
}

/// A DELETE request for a path or a `Route`.
pub fn delete(target: impl IntoPath) -> RequestBuilder {
    RequestBuilder::new(Method::DELETE, target)
}

/// A HEAD request for a path or a `Route`.
pub fn head(target: impl IntoPath) -> RequestBuilder {
    RequestBuilder::new(Method::HEAD, target)
}

/// An OPTIONS request for a path or a `Route`.
pub fn options(target: impl IntoPath) -> RequestBuilder {
    RequestBuilder::new(Method::OPTIONS, target)
}

/// A request under construction, from [`get`], [`post`] and the other
/// methods' fns. [`build`](RequestBuilder::build) finishes it.
///
/// Its methods panic on a value that can't be sent, such as a header name
/// with a space in it, since that's a mistake in the test.
pub struct RequestBuilder {
    request: http::request::Builder,
    cookies: Vec<String>,
    kind: RequestKind,
    body: Bytes,
}

impl RequestBuilder {
    fn new(method: Method, target: impl IntoPath) -> Self {
        Self {
            request: Request::builder().method(method).uri(target.into_path()),
            cookies: Vec::new(),
            kind: RequestKind::Document,
            body: Bytes::new(),
        }
    }

    /// Adds a header. A name given twice is sent twice, as two headers.
    pub fn header<K, V>(mut self, name: K, value: V) -> Self
    where
        K: TryInto<HeaderName>,
        K::Error: fmt::Display,
        V: TryInto<HeaderValue>,
        V::Error: fmt::Display,
    {
        let name = name
            .try_into()
            .unwrap_or_else(|e| panic!("invalid header name: {e}"));
        let value = value
            .try_into()
            .unwrap_or_else(|e| panic!("invalid value for header `{name}`: {e}"));
        self.request = self.request.header(name, value);
        self
    }

    /// Adds a cookie, percent-encoded as a browser sends it. The cookies
    /// go in one `Cookie` header, after any `Cookie` headers given with
    /// [`header`](RequestBuilder::header).
    pub fn cookie(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        let cookie = Cookie::new(name.into(), value.into());
        self.cookies.push(cookie.encoded().to_string());
        self
    }

    /// Sets the kind a [`RequestHead`] built from it reports. A request sent
    /// through the app doesn't carry it: the app works out a request's kind
    /// from the request itself.
    pub fn kind(mut self, kind: RequestKind) -> Self {
        self.kind = kind;
        self
    }

    /// Sets the body.
    pub fn body(mut self, body: impl Into<Bytes>) -> Self {
        self.body = body.into();
        self
    }

    /// Sets the body to `value` as JSON, with `content-type:
    /// application/json`.
    pub fn json(mut self, value: &impl Serialize) -> Self {
        let json = serde_json::to_vec(value)
            .unwrap_or_else(|e| panic!("couldn't serialize the body as JSON: {e}"));
        self.body = json.into();
        self.header(CONTENT_TYPE, "application/json")
    }

    /// Sets the body to `value` as a urlencoded form, with `content-type:
    /// application/x-www-form-urlencoded`.
    pub fn form(mut self, value: &impl Serialize) -> Self {
        let form = serde_urlencoded::to_string(value)
            .unwrap_or_else(|e| panic!("couldn't serialize the body as a form: {e}"));
        self.body = form.into();
        self.header(CONTENT_TYPE, "application/x-www-form-urlencoded")
    }

    /// The request, as the type it's used as: an `http::Request` to send
    /// with [`TestApp::request`](crate::TestApp::request), or a
    /// [`RequestHead`] to pass to `middleware`.
    pub fn build<T: FromRequestBuilder>(self) -> T {
        T::from_builder(self)
    }

    fn into_request(self) -> (Request<Bytes>, RequestKind) {
        let mut request = self.request;
        if !self.cookies.is_empty() {
            request = request.header(COOKIE, self.cookies.join("; "));
        }
        let request = request
            .body(self.body)
            .unwrap_or_else(|e| panic!("invalid request: {e}"));
        (request, self.kind)
    }
}

impl fmt::Debug for RequestBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RequestBuilder")
            .field("request", &self.request)
            .field("cookies", &self.cookies)
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

/// What [`RequestBuilder::build`] can build: an `http::Request<Bytes>` or a
/// [`RequestHead`].
pub trait FromRequestBuilder: sealed::Sealed + Sized {
    #[doc(hidden)]
    fn from_builder(builder: RequestBuilder) -> Self;
}

impl FromRequestBuilder for Request<Bytes> {
    fn from_builder(builder: RequestBuilder) -> Self {
        builder.into_request().0
    }
}

impl FromRequestBuilder for RequestHead {
    fn from_builder(builder: RequestBuilder) -> Self {
        let (request, kind) = builder.into_request();
        RequestHead::from_parts(request.into_parts().0, kind)
    }
}

mod sealed {
    pub trait Sealed {}
    impl Sealed for http::Request<bytes::Bytes> {}
    impl Sealed for next_server::RequestHead {}
}
