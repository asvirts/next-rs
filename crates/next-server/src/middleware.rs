//! Middleware: [`Middleware`], what `middleware.rs` returns, the traits the
//! generated code calls its fn through, and the pieces the router runs it
//! with.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use cookie::Cookie;
use http::header::{Entry, SET_COOKIE};
use http::{Extensions, HeaderMap, HeaderName, HeaderValue, Response, StatusCode, Uri, header};
use next_config::PathPattern;
use next_view::{Awaited, Error, Ready};

use crate::head::RequestHead;
use crate::route_files::{AwaitedFallible, Fallible};
use crate::set_cookie::CookieChanges;
use crate::{Body, Href};

/// What the app's middleware decides for a request: let it through, show
/// another page at its URL, send the visitor elsewhere, or answer it.
///
/// `middleware.rs`, beside `app/`, exports
/// `pub async fn middleware(req: next::RequestHead) -> next::Result<Middleware>`
/// (or a sync fn, or one returning `Middleware` itself), which sees every
/// request its optional `pub const MATCHER` covers, before routing:
///
/// ```ignore
/// use next::{Middleware, RequestHead};
///
/// use crate::Route;
///
/// pub const MATCHER: &[&str] = &["/dashboard/:path*"];
///
/// pub fn middleware(req: RequestHead) -> Middleware {
///     if req.cookies().has("session") {
///         Middleware::next()
///     } else {
///         Middleware::redirect(Route::Login)
///     }
/// }
/// ```
///
/// `next()` and `rewrite(..)` pass things on to the page or route handler
/// that answers: request headers with
/// [`request_header`](Middleware::request_header), response headers with
/// [`response_header`](Middleware::response_header), cookies with
/// [`cookie`](Middleware::cookie), and typed values with
/// [`with`](Middleware::with), which pages and handlers read with
/// [`next::request_ext`](crate::request_ext). A `redirect(..)` takes
/// response headers and cookies too:
///
/// ```ignore
/// pub async fn middleware(req: RequestHead) -> next::Result<Middleware> {
///     let Some(session) = req.cookies().get("session") else {
///         return Ok(Middleware::redirect(Route::Login));
///     };
///     let user = User::from_session(session.value()).await?;
///     Ok(Middleware::next()
///         .request_header("x-user-id", user.id.to_string())
///         .response_header("x-frame-options", "DENY")
///         .with(user))
/// }
/// ```
///
/// A test calls it directly and asks what it decided with
/// [`outcome`](Middleware::outcome), [`redirect_target`](Middleware::redirect_target),
/// [`rewrite_target`](Middleware::rewrite_target),
/// [`request_headers`](Middleware::request_headers),
/// [`response_headers`](Middleware::response_headers),
/// [`cookies`](Middleware::cookies) and
/// [`extension`](Middleware::extension).
pub struct Middleware {
    action: Action,
    request_headers: HeaderMap,
    response_headers: HeaderMap,
    cookies: Vec<Cookie<'static>>,
    extensions: Extensions,
    /// Why a header given to it can't be sent, which fails the request.
    invalid: Option<String>,
}

/// What a [`Middleware`] does, with what it needs to do it.
pub(crate) enum Action {
    Next,
    Rewrite(Target),
    Redirect { target: Target, permanent: bool },
    Respond(Response<Body>),
}

/// Which of its four outcomes a [`Middleware`] is, as
/// [`Middleware::outcome`] tells a test.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Outcome {
    /// [`Middleware::next`]: the request goes on to its page or route
    /// handler.
    Next,
    /// [`Middleware::rewrite`]: another page answers at the same URL.
    Rewrite,
    /// [`Middleware::redirect`]: the visitor is sent elsewhere.
    Redirect,
    /// [`Middleware::respond`]: middleware answered the request itself.
    Respond,
}

impl Middleware {
    /// Lets the request through to the page or route handler its URL
    /// matches, as Next's `NextResponse.next()` does.
    pub fn next() -> Self {
        Self::with_action(Action::Next)
    }

    /// Shows another page at the request's URL, as Next's
    /// `NextResponse.rewrite()` does: `target` is a `Route`, an [`Href`] or a
    /// path on this site, such as `"/blog/hello"`. The request keeps its
    /// query, and gains the target's, whose values win for a name both
    /// have. The browser's URL doesn't change.
    ///
    /// A `Route` is written with the app's `base_path`; a path given as a
    /// string is used as written, so under `base_path = "/docs"` it starts
    /// with `/docs` too.
    ///
    /// A rewrite never leaves the app: a target that isn't a path on this
    /// site, such as `https://example.com`, fails the request with a 500.
    pub fn rewrite(target: impl Into<Target>) -> Self {
        Self::with_action(Action::Rewrite(target.into()))
    }

    /// Sends the visitor to `target` with a 307, or a 308 with
    /// [`permanent`](Middleware::permanent), as Next's
    /// `NextResponse.redirect()` does: a `Route`, an [`Href`], or any URL,
    /// such as `https://example.com/login`. A `Route` is written with the
    /// app's `base_path`; a URL given as a string is used as written.
    pub fn redirect(target: impl Into<Target>) -> Self {
        Self::with_action(Action::Redirect {
            target: target.into(),
            permanent: false,
        })
    }

    /// Answers the request with `response`, which is sent as it is: it sets
    /// its own headers and cookies.
    pub fn respond<B: Into<Body>>(response: Response<B>) -> Self {
        Self::with_action(Action::Respond(response.map(Into::into)))
    }

    fn with_action(action: Action) -> Self {
        Self {
            action,
            request_headers: HeaderMap::new(),
            response_headers: HeaderMap::new(),
            cookies: Vec::new(),
            extensions: Extensions::new(),
            invalid: None,
        }
    }

    /// Whether the request goes on to a page or route handler: `next()` or
    /// `rewrite(..)`.
    fn goes_on(&self) -> bool {
        matches!(self.action, Action::Next | Action::Rewrite(_))
    }

    /// Whether the framework makes the response: any outcome but
    /// `respond(..)`.
    fn makes_response(&self) -> bool {
        !matches!(self.action, Action::Respond(_))
    }

    /// Sets the request header `name` to `value` for the page or route
    /// handler that answers, in place of any the request sent: it's what
    /// [`next::headers()`](crate::headers) and a handler's `req.headers()`
    /// see. Setting a name again replaces the earlier value.
    ///
    /// For `next()` and `rewrite(..)`; the other outcomes ignore it. A name
    /// or value that can't be a header fails the request with a 500.
    pub fn request_header<K, V>(mut self, name: K, value: V) -> Self
    where
        K: TryInto<HeaderName>,
        K::Error: fmt::Display,
        V: TryInto<HeaderValue>,
        V::Error: fmt::Display,
    {
        if self.goes_on() {
            self.header(Side::Request, name, value);
        }
        self
    }

    /// Sets the header `name` to `value` on the response, whichever page or
    /// route handler makes it, a streamed document included; a header the
    /// response sets itself wins. Setting a name again replaces the earlier
    /// value.
    ///
    /// For `next()`, `rewrite(..)` and `redirect(..)`; `respond(..)` sends
    /// its response as it is. A name or value that can't be a header fails
    /// the request with a 500.
    pub fn response_header<K, V>(mut self, name: K, value: V) -> Self
    where
        K: TryInto<HeaderName>,
        K::Error: fmt::Display,
        V: TryInto<HeaderValue>,
        V::Error: fmt::Display,
    {
        if self.makes_response() {
            self.header(Side::Response, name, value);
        }
        self
    }

    fn header<K, V>(&mut self, side: Side, name: K, value: V)
    where
        K: TryInto<HeaderName>,
        K::Error: fmt::Display,
        V: TryInto<HeaderValue>,
        V::Error: fmt::Display,
    {
        let name = match name.try_into() {
            Ok(name) => name,
            Err(e) => {
                self.invalid
                    .get_or_insert_with(|| format!("middleware set an invalid {side} header: {e}"));
                return;
            }
        };
        let value = match value.try_into() {
            Ok(value) => value,
            Err(e) => {
                self.invalid.get_or_insert_with(|| {
                    format!("middleware set the {side} header `{name}` to an invalid value: {e}")
                });
                return;
            }
        };
        let headers = match side {
            Side::Request => &mut self.request_headers,
            Side::Response => &mut self.response_headers,
        };
        headers.insert(name, value);
    }

    /// Sets `cookie`, as Next's `response.cookies.set()` does: the response
    /// sends it as a `Set-Cookie` header, before any the page or route
    /// handler sets, and the page or route handler that answers already
    /// sees it in [`next::cookies()`](crate::cookies) and `req.cookies()`.
    /// Its path is `/` unless it has one. Setting a name again replaces the
    /// earlier cookie.
    ///
    /// It takes a [`Cookie`], a `Cookie::build(..)` or a `(name, value)`
    /// pair. For `next()`, `rewrite(..)` and `redirect(..)`; `respond(..)`
    /// sends its response as it is. A cookie whose domain or path can't be
    /// written in a header fails the request with a 500.
    pub fn cookie(mut self, cookie: impl Into<Cookie<'static>>) -> Self {
        if self.makes_response() {
            let cookie = cookie.into();
            self.cookies.retain(|c| c.name() != cookie.name());
            self.cookies.push(cookie);
        }
        self
    }

    /// Hands `value` on to the page or route handler that answers, which
    /// reads it with [`next::request_ext::<T>()`](crate::request_ext), and
    /// [`RequestHead::extensions`] holds it: middleware resolves something,
    /// such as the signed-in user, once, as a typed value. A value of the
    /// same type replaces the earlier one.
    ///
    /// For `next()` and `rewrite(..)`; the other outcomes ignore it.
    pub fn with<T: Clone + Send + Sync + 'static>(mut self, value: T) -> Self {
        if self.goes_on() {
            self.extensions.insert(value);
        }
        self
    }

    /// Makes a [`redirect`](Middleware::redirect) permanent: a 308, which
    /// browsers and search engines remember. The other outcomes are left as
    /// they are.
    pub fn permanent(mut self) -> Self {
        if let Action::Redirect { permanent, .. } = &mut self.action {
            *permanent = true;
        }
        self
    }

    /// Which outcome this is.
    pub fn outcome(&self) -> Outcome {
        match self.action {
            Action::Next => Outcome::Next,
            Action::Rewrite(_) => Outcome::Rewrite,
            Action::Redirect { .. } => Outcome::Redirect,
            Action::Respond(_) => Outcome::Respond,
        }
    }

    /// Where a redirect sends the visitor; `None` for the other outcomes.
    /// It compares with a Route's: `Some(Route::Login.into())`.
    pub fn redirect_target(&self) -> Option<Target> {
        match &self.action {
            Action::Redirect { target, .. } => Some(target.clone()),
            _ => None,
        }
    }

    /// Whether a redirect is permanent (308) rather than temporary (307).
    /// `false` for the other outcomes.
    pub fn is_permanent(&self) -> bool {
        matches!(
            self.action,
            Action::Redirect {
                permanent: true,
                ..
            }
        )
    }

    /// The page a rewrite shows; `None` for the other outcomes. It compares
    /// with a Route's: `Some(Route::Search.into())`.
    pub fn rewrite_target(&self) -> Option<Target> {
        match &self.action {
            Action::Rewrite(target) => Some(target.clone()),
            _ => None,
        }
    }

    /// The request headers it sets for the page or route handler that
    /// answers.
    pub fn request_headers(&self) -> &HeaderMap {
        &self.request_headers
    }

    /// The headers it sets on the response.
    pub fn response_headers(&self) -> &HeaderMap {
        &self.response_headers
    }

    /// The cookies it sets, in order.
    pub fn cookies(&self) -> &[Cookie<'static>] {
        &self.cookies
    }

    /// The value of type `T` it hands on with [`with`](Middleware::with).
    pub fn extension<T: Send + Sync + 'static>(&self) -> Option<&T> {
        self.extensions.get::<T>()
    }

    /// What it does, and what it passes on, or why it can't be carried out.
    pub(crate) fn into_parts(self) -> Result<(Action, Downstream), Error> {
        if let Some(invalid) = self.invalid {
            return Err(MiddlewareError(invalid).into());
        }
        let cookies = CookieChanges::default();
        cookies.allow(true);
        for cookie in self.cookies {
            cookies
                .set(cookie)
                .map_err(|e| MiddlewareError(format!("middleware set a cookie it can't: {e}")))?;
        }
        cookies.allow(false);
        Ok((
            self.action,
            Downstream {
                request_headers: self.request_headers,
                response_headers: self.response_headers,
                cookies,
                extensions: self.extensions,
            },
        ))
    }
}

/// Which headers a header is set on.
#[derive(Clone, Copy)]
enum Side {
    Request,
    Response,
}

impl fmt::Display for Side {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Request => "request",
            Self::Response => "response",
        })
    }
}

/// What a [`Middleware`] passes on: to the request, for the page or route
/// handler that answers, and to the response.
pub(crate) struct Downstream {
    request_headers: HeaderMap,
    response_headers: HeaderMap,
    cookies: CookieChanges,
    extensions: Extensions,
}

impl Downstream {
    /// `head` as the page or route handler that answers sees it.
    pub fn head(&self, head: RequestHead) -> RequestHead {
        head.passed_on(
            &self.request_headers,
            &self.cookies,
            self.extensions.clone(),
        )
    }

    /// Adds the response headers and cookies to `res`: a header `res` sets
    /// itself wins, and the cookies' `Set-Cookie` headers go before its own,
    /// so a cookie it sets again wins too.
    pub fn finish(&self, res: &mut Response<Body>) {
        let headers = res.headers_mut();
        let own_cookies: Vec<HeaderValue> = match headers.entry(SET_COOKIE) {
            Entry::Occupied(entry) => entry.remove_entry_mult().1.collect(),
            Entry::Vacant(_) => Vec::new(),
        };
        for name in self.response_headers.keys() {
            if name == SET_COOKIE || !headers.contains_key(name) {
                for value in self.response_headers.get_all(name) {
                    headers.append(name, value.clone());
                }
            }
        }
        self.cookies.finish(headers);
        for value in own_cookies {
            headers.append(SET_COOKIE, value);
        }
    }
}

impl fmt::Debug for Middleware {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.action {
            Action::Next => f.write_str("Middleware::next()"),
            Action::Rewrite(target) => write!(f, "Middleware::rewrite({target:?})"),
            Action::Redirect { target, permanent } => {
                write!(f, "Middleware::redirect({target:?})")?;
                if *permanent {
                    f.write_str(".permanent()")?;
                }
                Ok(())
            }
            Action::Respond(response) => write!(f, "Middleware::respond({response:?})"),
        }?;
        for (name, value) in &self.request_headers {
            write!(f, ".request_header({name:?}, {value:?})")?;
        }
        for (name, value) in &self.response_headers {
            write!(f, ".response_header({name:?}, {value:?})")?;
        }
        for cookie in &self.cookies {
            write!(f, ".cookie({:?})", cookie.to_string())?;
        }
        if !self.extensions.is_empty() {
            f.write_str(".with(..)")?;
        }
        Ok(())
    }
}

/// Where middleware sends a request: a page of the app, from a `Route` or an
/// [`Href`], a path on this site, or, for a redirect, any URL. `Display`
/// gives it as it's sent, so targets compare by where they lead:
/// `Target::from(Route::Login)` equals `Target::from("/login")`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Target(String);

impl Target {
    /// The target as it's sent, such as `/login` or `https://example.com`.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<Href> for Target {
    fn from(href: Href) -> Self {
        Self(href.to_string())
    }
}

impl From<&Href> for Target {
    fn from(href: &Href) -> Self {
        Self(href.to_string())
    }
}

impl From<&str> for Target {
    fn from(target: &str) -> Self {
        Self(target.to_owned())
    }
}

impl From<String> for Target {
    fn from(target: String) -> Self {
        Self(target)
    }
}

/// A [`Middleware`] that can't be carried out, such as a rewrite to another
/// site: a failure of the request, like any other middleware error.
#[derive(Debug)]
struct MiddlewareError(String);

impl fmt::Display for MiddlewareError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for MiddlewareError {}

/// The URL a rewrite to `target` is routed as: the target's path, with
/// `original`'s query and then the target's, whose values win for a name
/// both have. Its fragment is dropped, since a request has none.
pub(crate) fn rewritten(original: &Uri, target: &Target) -> Result<Uri, Error> {
    let raw = target.as_str();
    let raw = raw.split_once('#').map_or(raw, |(before, _)| before);
    // `//host` and `/\host` are other sites to a browser.
    if !raw.starts_with('/') || raw.starts_with("//") || raw.starts_with("/\\") {
        return Err(MiddlewareError(format!(
            "middleware rewrote a request to `{target}`, which isn't a path on this site; a \
             rewrite shows one of the app's own pages, so redirect to other sites instead"
        ))
        .into());
    }
    let (path, query) = raw.split_once('?').unwrap_or((raw, ""));
    let query = merge_query(original.query().unwrap_or(""), query);
    let uri = if query.is_empty() {
        path.to_owned()
    } else {
        format!("{path}?{query}")
    };
    uri.parse().map_err(|e| {
        MiddlewareError(format!(
            "middleware rewrote a request to `{target}`, which isn't a valid path: {e}"
        ))
        .into()
    })
}

/// `original`'s pairs whose names `target` doesn't have, then `target`'s.
fn merge_query(original: &str, target: &str) -> String {
    let name = |pair: &str| {
        pair.split_once('=')
            .map_or(pair, |(name, _)| name)
            .to_owned()
    };
    let target: Vec<&str> = target.split('&').filter(|p| !p.is_empty()).collect();
    let names: Vec<String> = target.iter().map(|p| name(p)).collect();
    original
        .split('&')
        .filter(|p| !p.is_empty() && !names.contains(&name(p)))
        .chain(target)
        .collect::<Vec<_>>()
        .join("&")
}

/// The response for a redirect to `target`: a 307, or a 308 when it's
/// `permanent`.
pub(crate) fn redirect(target: &Target, permanent: bool) -> Result<Response<Body>, Error> {
    let location = HeaderValue::from_str(target.as_str()).map_err(|_| {
        MiddlewareError(format!(
            "middleware redirected a request to `{target}`, which can't be sent as a \
             `Location` header"
        ))
    })?;
    let status = if permanent {
        StatusCode::PERMANENT_REDIRECT
    } else {
        StatusCode::TEMPORARY_REDIRECT
    };
    Ok(Response::builder()
        .status(status)
        .header(header::LOCATION, location)
        .body(Body::empty())
        .expect("a status and a valid header make a valid response"))
}

/// The app's middleware: its fn, and the patterns of its `MATCHER`, if it
/// has one.
#[derive(Clone)]
pub(crate) struct AppMiddleware {
    pub call: fn(RequestHead) -> MiddlewareFuture,
    matcher: Option<Arc<[PathPattern]>>,
}

impl AppMiddleware {
    /// `call`, run on the paths `matcher`'s patterns match, or on every path
    /// without one. build.rs has checked every pattern.
    pub fn new(call: fn(RequestHead) -> MiddlewareFuture, matcher: Option<&[&str]>) -> Self {
        let matcher = matcher.map(|patterns| {
            patterns
                .iter()
                .map(|pattern| {
                    PathPattern::parse(pattern).unwrap_or_else(|e| panic!("in `MATCHER`: {e}"))
                })
                .collect()
        });
        Self { call, matcher }
    }

    /// Whether middleware runs on a request for the encoded `path`: one its
    /// `MATCHER` covers, or any without one. Framework paths (`/_next/…`)
    /// never reach it.
    pub fn runs_on(&self, path: &str) -> bool {
        if path == "/_next" || path.starts_with("/_next/") {
            return false;
        }
        self.matcher.as_ref().is_none_or(|patterns| {
            patterns
                .iter()
                .any(|pattern| pattern.matches(path).is_some())
        })
    }
}

/// The future of what middleware decided, boxed.
pub type MiddlewareFuture = Pin<Box<dyn Future<Output = Result<Middleware, Error>> + Send>>;

/// Puts `$item`, a trait for `middleware` fns, under the `on_unimplemented`
/// diagnostic, with `$message` as its headline. See
/// [`__page_fn_diagnostic!`](crate::__page_fn_diagnostic).
#[doc(hidden)]
#[macro_export]
macro_rules! __middleware_fn_diagnostic {
    ($message:literal, $item:item) => {
        #[diagnostic::on_unimplemented(
            message = $message,
            label = "this `middleware` fn has the wrong signature",
            note = "a middleware.rs exports `pub fn middleware(req: next::RequestHead) -> Middleware`, which may be an `async fn`",
            note = "middleware that can fail returns `next::Result<Middleware>` instead",
            note = "it returns `Middleware::next()`, `Middleware::rewrite(..)`, `Middleware::redirect(..)` or `Middleware::respond(..)`"
        )]
        $item
    };
}

crate::__middleware_fn_diagnostic! {
    "`{Self}` isn't a `middleware` fn that next.rs can call",
    /// A `middleware` fn: `middleware(req)`, sync or async, returning
    /// [`Middleware`] or `next::Result<Middleware>`. `Marker` tells the
    /// impls apart and is always inferred.
    pub trait MiddlewareFn<Marker> {
        /// Calls the middleware with the request's head.
        fn call(self, req: RequestHead) -> MiddlewareFuture;
    }
}

// One impl per shape, as for the Route files' fns, so that a fn of none of
// them is reported with the diagnostic above rather than a bound inside one.
impl<F> MiddlewareFn<Ready> for F
where
    F: FnOnce(RequestHead) -> Middleware,
{
    fn call(self, req: RequestHead) -> MiddlewareFuture {
        Box::pin(std::future::ready(Ok(self(req))))
    }
}

impl<F> MiddlewareFn<Fallible> for F
where
    F: FnOnce(RequestHead) -> Result<Middleware, Error>,
{
    fn call(self, req: RequestHead) -> MiddlewareFuture {
        Box::pin(std::future::ready(self(req)))
    }
}

impl<F, Fut> MiddlewareFn<Awaited> for F
where
    F: FnOnce(RequestHead) -> Fut,
    Fut: Future<Output = Middleware> + Send + 'static,
{
    fn call(self, req: RequestHead) -> MiddlewareFuture {
        let decided = self(req);
        Box::pin(async move { Ok(decided.await) })
    }
}

impl<F, Fut> MiddlewareFn<AwaitedFallible> for F
where
    F: FnOnce(RequestHead) -> Fut,
    Fut: Future<Output = Result<Middleware, Error>> + Send + 'static,
{
    fn call(self, req: RequestHead) -> MiddlewareFuture {
        Box::pin(self(req))
    }
}

/// Declares the module `$name` with a `call` fn that calls a `middleware`
/// fn through [`MiddlewareFn`], under a trait whose `on_unimplemented`
/// message is `$message`, which names the file.
#[doc(hidden)]
#[macro_export]
macro_rules! __middleware_fn {
    ($name:ident, $message:literal) => {
        #[doc(hidden)]
        pub mod $name {
            $crate::__middleware_fn_diagnostic! {
                $message,
                pub trait Middleware<A>: $crate::__private::MiddlewareFn<A> {}
            }

            impl<F: $crate::__private::MiddlewareFn<A>, A> Middleware<A> for F {}

            /// Calls `middleware` with the request's head.
            pub fn call<F: Middleware<A>, A>(
                middleware: F,
                req: $crate::RequestHead,
            ) -> $crate::__private::MiddlewareFuture {
                $crate::__private::MiddlewareFn::call(middleware, req)
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rewrite(original: &str, target: &str) -> Result<String, String> {
        rewritten(&original.parse().unwrap(), &target.into())
            .map(|uri| uri.to_string())
            .map_err(|e| e.to_string())
    }

    #[test]
    fn a_rewrite_keeps_the_query_and_the_targets_values_win() {
        assert_eq!(rewrite("/a", "/b").unwrap(), "/b");
        assert_eq!(rewrite("/a?x=1", "/b").unwrap(), "/b?x=1");
        assert_eq!(rewrite("/a", "/b?y=2").unwrap(), "/b?y=2");
        assert_eq!(rewrite("/a?x=1&y=1", "/b?y=2").unwrap(), "/b?x=1&y=2");
        assert_eq!(rewrite("/a?x=1", "/b#top").unwrap(), "/b?x=1");
    }

    #[test]
    fn a_rewrite_never_leaves_the_site() {
        for target in [
            "https://example.com/",
            "//example.com",
            "/\\example.com",
            "b",
        ] {
            let err = rewrite("/a", target).unwrap_err();
            assert!(err.contains("isn't a path on this site"), "{err}");
        }
    }

    #[test]
    fn framework_paths_never_reach_middleware() {
        let any = AppMiddleware::new(|_| Box::pin(async { Ok(Middleware::next()) }), None);
        assert!(any.runs_on("/"));
        assert!(any.runs_on("/missing"));
        assert!(any.runs_on("/_nextish"));
        assert!(!any.runs_on("/_next"));
        assert!(!any.runs_on("/_next/dev/client.js"));

        let all = AppMiddleware::new(
            |_| Box::pin(async { Ok(Middleware::next()) }),
            Some(&["/:path*"]),
        );
        assert!(all.runs_on("/a"));
        assert!(!all.runs_on("/_next/x"));
    }
}
