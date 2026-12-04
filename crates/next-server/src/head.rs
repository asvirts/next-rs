//! [`RequestHead`]: the request being answered, without its body, and the
//! views of it that Request reads return.

use std::fmt;
use std::ops::Deref;
use std::sync::Arc;

use cookie::Cookie;
use http::header::COOKIE;
use http::{Extensions, HeaderMap, HeaderValue, Method, Uri};
use next_view::Error;

use crate::query::Query;
use crate::set_cookie::{Change, CookieChanges, SetCookieError};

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
    /// The app's `base_path`, which [`path`](RequestHead::path) is below.
    base_path: &'static str,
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
            base_path: "",
        }
    }

    /// This head for an app served under `base_path`, which
    /// [`path`](RequestHead::path) is below.
    pub(crate) fn with_base_path(mut self, base_path: &'static str) -> Self {
        self.base_path = base_path;
        self
    }

    /// This head with the URL `uri`, as a middleware rewrite leaves it. Its
    /// kind stays the kind of the URL as it was sent.
    pub(crate) fn with_uri(mut self, uri: Uri) -> Self {
        self.uri = uri;
        self
    }

    /// This head as middleware passes it on: with `headers` in place of the
    /// request's own of the same names, `cookies` set, in its cookies and
    /// its `Cookie` header, and `extensions` added.
    pub(crate) fn passed_on(
        mut self,
        headers: &HeaderMap,
        cookies: &CookieChanges,
        extensions: Extensions,
    ) -> Self {
        if !headers.is_empty() || !cookies.is_empty() {
            let mut map = HeaderMap::clone(&self.headers);
            for name in headers.keys() {
                map.remove(name);
                for value in headers.get_all(name) {
                    map.append(name, value.clone());
                }
            }
            // A `Cookie` header middleware set is what the request sent.
            let sent = Cookies::parse(&map);
            if !cookies.is_empty() {
                let now = cookies.apply(&sent.cookies);
                let header = now
                    .iter()
                    .map(|cookie| cookie.encoded().to_string())
                    .collect::<Vec<_>>()
                    .join("; ");
                map.remove(COOKIE);
                if !now.is_empty()
                    && let Ok(header) = HeaderValue::try_from(header)
                {
                    map.insert(COOKIE, header);
                }
                self.cookies = Cookies {
                    cookies: now.into(),
                    changes: None,
                };
            } else {
                self.cookies = sent;
            }
            self.headers = Headers(Arc::new(map));
        }
        self.extensions.extend(extensions);
        self
    }

    /// The method, such as `GET`.
    pub fn method(&self) -> &Method {
        &self.method
    }

    /// The URL as it was sent, `base_path` and all.
    pub fn uri(&self) -> &Uri {
        &self.uri
    }

    /// The URL's path below `base_path`, still encoded, without the query:
    /// `/blog/hello` for `/docs/blog/hello` with `base_path = "/docs"`, and
    /// `/` for `/docs` itself. It's the path `MATCHER`'s patterns and the
    /// URL rules are written against. Without a `base_path`, it's the
    /// URL's whole path.
    ///
    /// A head built by `next_test::request` has no `base_path`, so a test
    /// of middleware builds it from the path below it, such as
    /// `request::get("/dashboard")`.
    pub fn path(&self) -> &str {
        let path = self.uri.path();
        match path.strip_prefix(self.base_path) {
            Some("") => "/",
            Some(below) if below.starts_with('/') => below,
            _ => path,
        }
    }

    /// The request's headers, read-only.
    pub fn headers(&self) -> &Headers {
        &self.headers
    }

    /// The cookies the request sent.
    pub fn cookies(&self) -> &Cookies {
        &self.cookies
    }

    /// The app's `base_path`, empty when it has none.
    pub(crate) fn base_path(&self) -> &'static str {
        self.base_path
    }

    /// The URL's query, decoded.
    pub fn search_params(&self) -> Query {
        Query::from(self.uri.query().unwrap_or(""))
    }

    /// What kind of request this is.
    pub fn kind(&self) -> RequestKind {
        self.kind
    }

    /// The typed values middleware added to the request with
    /// [`Middleware::with`](crate::Middleware::with), which
    /// [`next::request_ext`](crate::request_ext) reads too.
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

/// The request's cookies, in the order it sent them.
///
/// [`next::cookies()`](crate::cookies) returns it:
/// `next::cookies().await?.get("session")`. Values are percent-decoded, as
/// Next decodes them. A name may repeat: [`get`](Cookies::get) gives the
/// first, [`get_all`](Cookies::get_all) every one.
///
/// In a route handler, [`set`](Cookies::set) and
/// [`delete`](Cookies::delete) change them: each change becomes a
/// `Set-Cookie` header on the handler's response, and this handle and every
/// later `next::cookies()` in the request see it, as in Next:
///
/// ```ignore
/// pub async fn post() -> next::Result<&'static str> {
///     next::cookies().await?.set(
///         next::Cookie::build(("session", token())).http_only(true).secure(true),
///     )?;
///     Ok("signed in")
/// }
/// ```
///
/// Anywhere else, such as in a page, layout, component or `metadata`
/// export, they return an error, since the response has started by then.
#[derive(Clone, Default)]
pub struct Cookies {
    cookies: Arc<[Cookie<'static>]>,
    /// The request's cookie changes, which `set` and `delete` make: `None`
    /// for a request head's own cookies, which are only what it sent.
    changes: Option<Arc<CookieChanges>>,
}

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
        Self {
            cookies: cookies.into(),
            changes: None,
        }
    }

    /// These cookies as they are once the request's `changes` apply, with
    /// `set` and `delete` making more.
    pub(crate) fn with_changes(&self, changes: Arc<CookieChanges>) -> Self {
        Self {
            cookies: changes.apply(&self.cookies).into(),
            changes: Some(changes),
        }
    }

    /// The first cookie called `name`.
    pub fn get(&self, name: &str) -> Option<&Cookie<'static>> {
        self.cookies.iter().find(|cookie| cookie.name() == name)
    }

    /// Every cookie called `name`, in order.
    pub fn get_all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Cookie<'static>> {
        self.cookies
            .iter()
            .filter(move |cookie| cookie.name() == name)
    }

    /// Whether there's a cookie called `name`.
    pub fn has(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    /// Every cookie, in order.
    pub fn iter(&self) -> impl Iterator<Item = &Cookie<'static>> {
        self.cookies.iter()
    }

    /// Sets `cookie`, in a route handler: the handler's response sends it as
    /// a `Set-Cookie` header, after any the handler set itself, and reads
    /// that follow in the request see it. Its path is `/` unless it has one,
    /// as in Next. Setting a name again replaces the earlier change.
    ///
    /// It takes a [`Cookie`], a `Cookie::build(..)` or a `(name, value)`
    /// pair. Anywhere but a route handler it returns an error saying where
    /// cookies can be set; so does a cookie whose domain or path can't be
    /// written in a header.
    pub fn set(&mut self, cookie: impl Into<Cookie<'static>>) -> Result<(), Error> {
        let changes = self.changes.as_ref().ok_or(SetCookieError::ReadOnly)?;
        let change = changes.set(cookie.into())?;
        self.apply(&change);
        Ok(())
    }

    /// Deletes the cookie `name`, in a route handler: the handler's response
    /// sends it empty and expired, with the path `/`, as Next does, and
    /// reads that follow in the request no longer see it. Anywhere but a
    /// route handler it returns an error saying where cookies can be set.
    pub fn delete(&mut self, name: &str) -> Result<(), Error> {
        let changes = self.changes.as_ref().ok_or(SetCookieError::ReadOnly)?;
        let change = changes.delete(name)?;
        self.apply(&change);
        Ok(())
    }

    /// Applies `change` to this handle's cookies.
    fn apply(&mut self, change: &Change) {
        let mut cookies = self.cookies.to_vec();
        change.apply(&mut cookies);
        self.cookies = cookies.into();
    }
}

impl fmt::Debug for Cookies {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.cookies.iter()).finish()
    }
}
