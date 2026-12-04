//! [`RequestHead`]: the request being answered, without its body, and the
//! read-only views of it that Request reads return.

use std::fmt;
use std::ops::Deref;
use std::sync::Arc;

use cookie::Cookie;
use http::header::COOKIE;
use http::{Extensions, HeaderMap, Method, Uri};

use crate::query::Query;

/// The head of the request being answered: its method, URL, headers and
/// cookies, what kind of request it is, and the typed values middleware
/// added to it. Its reads are synchronous, because it is the request itself.
///
/// Pages, layouts, components and `metadata` exports reach the same values
/// through the Request reads, such as [`next::headers()`](crate::headers)
/// and [`next::cookies()`](crate::cookies). A test builds one with
/// `next_test::request`.
#[derive(Debug, Clone)]
pub struct RequestHead {
    method: Method,
    uri: Uri,
    headers: Headers,
    cookies: Cookies,
    kind: RequestKind,
    extensions: Extensions,
}

impl RequestHead {
    /// The head of a request with `parts`' method, URL and headers, of
    /// `kind`, with its cookies parsed from its `Cookie` headers and no
    /// extensions. The service builds one for every request, and
    /// `next_test::request` builds one for a test.
    #[doc(hidden)]
    pub fn from_parts(parts: http::request::Parts, kind: RequestKind) -> Self {
        let cookies = Cookies::parse(&parts.headers);
        Self {
            method: parts.method,
            uri: parts.uri,
            headers: Headers(Arc::new(parts.headers)),
            cookies,
            kind,
            extensions: Extensions::new(),
        }
    }

    /// The method, such as `GET`.
    pub fn method(&self) -> &Method {
        &self.method
    }

    /// The URL as it was sent.
    pub fn uri(&self) -> &Uri {
        &self.uri
    }

    /// The URL's path, still encoded, without the query: `/blog/hello`.
    pub fn path(&self) -> &str {
        self.uri.path()
    }

    /// The request's headers, read-only.
    pub fn headers(&self) -> &Headers {
        &self.headers
    }

    /// The cookies the request sent.
    pub fn cookies(&self) -> &Cookies {
        &self.cookies
    }

    /// The URL's query, decoded.
    pub fn search_params(&self) -> Query {
        Query::from(self.uri.query().unwrap_or(""))
    }

    /// What kind of request this is.
    pub fn kind(&self) -> RequestKind {
        self.kind
    }

    /// The typed values middleware added to the request.
    pub fn extensions(&self) -> &Extensions {
        &self.extensions
    }
}

/// What a request is for, as [`RequestHead::kind`] tells it, so that
/// middleware can treat each kind its own way.
///
/// Every variant exists now, so that code matching on them won't change as
/// the framework starts sending each kind. For now a request whose URL a
/// route handler matches is a [`RouteHandler`](RequestKind::RouteHandler),
/// and every other request is a [`Document`](RequestKind::Document).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RequestKind {
    /// A browser loading a page as a whole document.
    Document,
    /// The client router fetching a page it navigates to.
    SoftNavigation,
    /// The client router prefetching a page a link points to.
    Prefetch,
    /// A form or client call running a server action.
    Action,
    /// A request answered by a route handler or a metadata file.
    RouteHandler,
}

/// The request's headers, read-only: it derefs to an [`http::HeaderMap`],
/// with no way to change it.
///
/// [`next::headers()`](crate::headers) returns it:
///
/// ```
/// # async fn f() -> Result<(), next_server::NoRequestContext> {
/// let headers = next_server::headers().await?;
/// let language = headers.get("accept-language");
/// # Ok(())
/// # }
/// ```
///
/// It can't change the request's headers:
///
/// ```compile_fail
/// # async fn f() -> Result<(), next_server::NoRequestContext> {
/// let mut headers = next_server::headers().await?;
/// headers.insert("x-tag", http::HeaderValue::from_static("1"));
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct Headers(Arc<HeaderMap>);

impl Deref for Headers {
    type Target = HeaderMap;

    fn deref(&self) -> &HeaderMap {
        &self.0
    }
}

impl fmt::Debug for Headers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&*self.0, f)
    }
}

/// The cookies a request sent, in the order it sent them, read-only.
///
/// [`next::cookies()`](crate::cookies) returns it:
/// `next::cookies().await?.get("session")`. Values are percent-decoded, as
/// Next decodes them. A name may repeat: [`get`](Cookies::get) gives the
/// first, [`get_all`](Cookies::get_all) every one.
#[derive(Clone, Default)]
pub struct Cookies(Arc<[Cookie<'static>]>);

impl Cookies {
    /// Parses every `Cookie` header in `headers`, in order. A pair that
    /// isn't `name=value`, or a header that isn't UTF-8, is skipped.
    fn parse(headers: &HeaderMap) -> Self {
        let cookies: Vec<_> = headers
            .get_all(COOKIE)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .flat_map(|value| Cookie::split_parse_encoded(value.to_owned()))
            .filter_map(Result::ok)
            .collect();
        Self(cookies.into())
    }

    /// The first cookie called `name`.
    pub fn get(&self, name: &str) -> Option<&Cookie<'static>> {
        self.0.iter().find(|cookie| cookie.name() == name)
    }

    /// Every cookie called `name`, in order.
    pub fn get_all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Cookie<'static>> {
        self.0.iter().filter(move |cookie| cookie.name() == name)
    }

    /// Whether the request sent a cookie called `name`.
    pub fn has(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    /// Every cookie, in order.
    pub fn iter(&self) -> impl Iterator<Item = &Cookie<'static>> {
        self.0.iter()
    }
}

impl fmt::Debug for Cookies {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.0.iter()).finish()
    }
}
