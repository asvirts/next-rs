//! Route handlers: [`Request`], what a `route.rs` fn is handed, the traits
//! the generated code calls those fns through, and how a matched handler
//! answers each method.

use std::error::Error as StdError;
use std::fmt;
use std::future::Future;
use std::ops::Deref;
use std::pin::Pin;
use std::sync::Mutex;
use std::task::{Context, Poll};

use bytes::{Bytes, BytesMut};
use http::{Method, Response, StatusCode, header};
use http_body::Frame;
use next_view::{Awaited, Error, Ready};
use serde::de::DeserializeOwned;

use crate::head::RequestHead;
use crate::instrumentation::RouteType;
use crate::outcome::{self, Outcome};
use crate::route_files::{AwaitedFallible, Fallible};
use crate::{Body, IntoResponse, Mode, context, failure, responses};

/// What a request body's errors are boxed as.
type BoxError = Box<dyn StdError + Send + Sync>;

/// The request a route handler answers: its head, which it derefs to, and
/// its body, which [`bytes`](Request::bytes), [`text`](Request::text),
/// [`json`](Request::json) and [`form`](Request::form) read.
///
/// ```ignore
/// pub async fn post(req: next::Request) -> next::Result<next::Json<Saved>> {
///     let signature = req.headers().get("x-signature").cloned();
///     let event: Event = req.json().await?;
///     Ok(next::Json(save(event, signature).await?))
/// }
/// ```
///
/// Reading the body takes the request, so the head's values a handler needs
/// afterwards are read first; the Request reads, such as
/// [`next::headers()`](crate::headers), see the same head throughout. As in
/// Next, there's no limit on the body's size.
pub struct Request {
    head: RequestHead,
    /// In a mutex only so that the request is `Sync`.
    body: Mutex<Pin<Box<dyn http_body::Body<Data = Bytes, Error = BoxError> + Send>>>,
}

impl Request {
    /// The request with `head` and the body `body`, which any Adapter's
    /// body type can be.
    pub(crate) fn new<B>(head: RequestHead, body: B) -> Self
    where
        B: http_body::Body + Send + 'static,
        B::Data: Into<Bytes>,
        B::Error: Into<BoxError>,
    {
        Self {
            head,
            body: Mutex::new(Box::pin(Incoming(Box::pin(body)))),
        }
    }

    /// This request with the head `head`, as a middleware rewrite leaves it.
    pub(crate) fn with_head(mut self, head: RequestHead) -> Self {
        self.head = head;
        self
    }

    /// The whole body, once it has arrived.
    pub async fn bytes(self) -> Result<Bytes, Error> {
        let mut body = self.body.into_inner().unwrap_or_else(|e| e.into_inner());
        let mut out = BytesMut::new();
        while let Some(frame) = std::future::poll_fn(|cx| body.as_mut().poll_frame(cx)).await {
            let frame = frame.map_err(|e| BodyError::new("couldn't be read", e))?;
            if let Ok(data) = frame.into_data() {
                out.extend_from_slice(&data);
            }
        }
        Ok(out.freeze())
    }

    /// The whole body as text. It fails if the body isn't UTF-8.
    pub async fn text(self) -> Result<String, Error> {
        let bytes = self.bytes().await?;
        String::from_utf8(bytes.into()).map_err(|e| BodyError::new("isn't UTF-8", e).into())
    }

    /// The whole body, parsed as JSON into `T`, whatever its
    /// `content-type`, as Next's `req.json()` does. It fails if the body
    /// isn't JSON that `T` deserializes from.
    pub async fn json<T: DeserializeOwned>(self) -> Result<T, Error> {
        let bytes = self.bytes().await?;
        serde_json::from_slice(&bytes)
            .map_err(|e| BodyError::new("isn't the JSON expected", e).into())
    }

    /// The whole body, parsed as a urlencoded form
    /// (`application/x-www-form-urlencoded`) into `T`. It fails if the body
    /// isn't a form that `T` deserializes from.
    pub async fn form<T: DeserializeOwned>(self) -> Result<T, Error> {
        let bytes = self.bytes().await?;
        serde_urlencoded::from_bytes(&bytes)
            .map_err(|e| BodyError::new("isn't the form expected", e).into())
    }
}

impl Deref for Request {
    type Target = RequestHead;

    fn deref(&self) -> &RequestHead {
        &self.head
    }
}

impl fmt::Debug for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Request")
            .field("head", &self.head)
            .finish_non_exhaustive()
    }
}

/// An Adapter's request body, with its chunks as `Bytes` and its errors
/// boxed.
struct Incoming<B>(Pin<Box<B>>);

impl<B> http_body::Body for Incoming<B>
where
    B: http_body::Body,
    B::Data: Into<Bytes>,
    B::Error: Into<BoxError>,
{
    type Data = Bytes;
    type Error = BoxError;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, BoxError>>> {
        self.0
            .as_mut()
            .poll_frame(cx)
            .map(|frame| frame.map(|f| f.map(|f| f.map_data(Into::into)).map_err(Into::into)))
    }

    fn is_end_stream(&self) -> bool {
        self.0.is_end_stream()
    }

    fn size_hint(&self) -> http_body::SizeHint {
        self.0.size_hint()
    }
}

/// A request body that couldn't be read, or isn't what a handler asked for.
#[derive(Debug)]
struct BodyError {
    what: &'static str,
    source: BoxError,
}

impl BodyError {
    fn new(what: &'static str, source: impl Into<BoxError>) -> Self {
        Self {
            what,
            source: source.into(),
        }
    }
}

impl fmt::Display for BodyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the request body {}", self.what)
    }
}

impl StdError for BodyError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        Some(&*self.source)
    }
}

/// The future of a route handler's response, boxed.
pub type HandlerFuture = Pin<Box<dyn Future<Output = Result<Response<Body>, Error>> + Send>>;

/// One method's route handler, ready to be called with the request.
pub type HandlerCall = Box<dyn FnOnce(Request) -> HandlerFuture + Send>;

/// A route handler the router matched, not yet called: the methods its
/// `route.rs` exports, with its Segment's params. The generated matcher
/// builds one.
pub struct RouteHandler {
    methods: Vec<(Method, HandlerCall)>,
    route: &'static str,
}

impl RouteHandler {
    /// A handler that answers no method yet.
    #[doc(hidden)]
    pub fn new() -> Self {
        Self {
            methods: Vec::new(),
            route: "",
        }
    }

    /// This handler with the pattern of its route, as its folders spell it,
    /// such as `/api/posts/[id]`: what its spans and `on_request_error`
    /// report. The generated `__next_app()` passes it.
    #[doc(hidden)]
    pub fn with_route(mut self, route: &'static str) -> Self {
        self.route = route;
        self
    }

    /// The pattern of its route.
    pub(crate) fn route(&self) -> &'static str {
        self.route
    }

    /// This handler with `call` answering the method `name`, as route.rs
    /// spells it (`get`), if route.rs exports it.
    #[doc(hidden)]
    pub fn method(mut self, name: &str, call: Option<HandlerCall>) -> Self {
        let method = Method::from_bytes(name.to_ascii_uppercase().as_bytes())
            .expect("route.rs exports are named after methods");
        if let Some(call) = call {
            self.methods.push((method, call));
        }
        self
    }

    /// Takes the handler for `method`, if route.rs exports it.
    fn take(&mut self, method: &Method) -> Option<HandlerCall> {
        let i = self.methods.iter().position(|(m, _)| m == method)?;
        Some(self.methods.swap_remove(i).1)
    }

    /// The `Allow` header's value, as Next writes it: the methods route.rs
    /// exports, `HEAD` when it exports `GET`, and `OPTIONS`, in alphabetical
    /// order.
    fn allow(&self) -> String {
        let mut allow: Vec<&str> = self.methods.iter().map(|(m, _)| m.as_str()).collect();
        if allow.contains(&"GET") {
            allow.push("HEAD");
        }
        allow.push("OPTIONS");
        allow.sort_unstable();
        allow.dedup();
        allow.join(", ")
    }
}

impl Default for RouteHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for RouteHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RouteHandler")
            .field("methods", &self.allow())
            .finish_non_exhaustive()
    }
}

/// Answers `req` with `handler`, as Next does: a method route.rs exports
/// runs its fn; `HEAD` falls back to `get` (the router drops the body);
/// `OPTIONS` without an export answers 204; any other method 405. Both carry
/// `Allow`.
///
/// The fn's `Err` answers as its outcome: a Redirect with a 307 or 308, and
/// NotFound, Forbidden and Unauthorized with an empty 404, 403 or 401, since
/// a handler answers raw responses and no boundary page renders. Any other
/// error is a failure (see [`failure`]).
///
/// Cookies may be set while the fn runs. The ones it set become
/// `Set-Cookie` headers on its response, after its own, or on its Redirect;
/// any other outcome drops them.
pub(crate) async fn respond(mut handler: RouteHandler, req: Request) -> Response<Body> {
    let method = req.method().clone();
    let call = match handler.take(&method) {
        Some(call) => call,
        None if method == Method::HEAD && handler.methods.iter().any(|(m, _)| m == Method::GET) => {
            handler.take(&Method::GET).expect("just found")
        }
        None => {
            let status = if method == Method::OPTIONS {
                StatusCode::NO_CONTENT
            } else {
                StatusCode::METHOD_NOT_ALLOWED
            };
            return Response::builder()
                .status(status)
                .header(header::ALLOW, handler.allow())
                .body(Body::empty())
                .expect("method names are valid header values");
        }
    };
    // Cookies may be set while the handler runs, not while its body streams.
    let cookies = context::current().map(|ctx| ctx.cookie_changes.clone());
    if let Some(cookies) = &cookies {
        cookies.allow(true);
    }
    let result = call(req).await;
    // As in Next, the cookies a handler set go with its response or its
    // Redirect, and are dropped when it answers any other way.
    let (mut res, keep_cookies) = match result {
        Ok(res) => (res, true),
        Err(error) => match outcome::of(error) {
            Outcome::Redirect(target) => (responses::redirect_to(&target), true),
            Outcome::NotFound => (StatusCode::NOT_FOUND.into_response(), false),
            Outcome::Forbidden => (StatusCode::FORBIDDEN.into_response(), false),
            Outcome::Unauthorized => (StatusCode::UNAUTHORIZED.into_response(), false),
            Outcome::Failure(error) => (failure(error), false),
        },
    };
    // Its failure, or a response's own, such as a `Json` that didn't
    // serialize, logged already.
    if let Some(error) = failure::take_unreported(&mut res) {
        failure::tell_app(&error, RouteType::RouteHandler).await;
    }
    if let Some(cookies) = cookies {
        if keep_cookies {
            cookies.finish(res.headers_mut());
        } else {
            cookies.discard();
        }
    }
    res
}

/// The 500 a route handler's failure answers, as `text/plain`: the full
/// error in dev and tests, and only its digest in production (ADR-0006).
/// It's logged once, with its digest, and marked for whoever sends the
/// response to give to the app's `on_request_error`.
pub(crate) fn failure(error: Error) -> Response<Body> {
    let digest = failure::log(&error, "a route handler failed");
    // Outside a request, as when a test converts a response by hand, it's
    // as cautious as production.
    let mode = context::current().map_or(Mode::Production, |ctx| ctx.mode);
    let body = match mode {
        Mode::Production => format!(
            "Internal Server Error: a server-side exception has occurred (see the server logs \
             for more information).\nDigest: {digest}\n"
        ),
        Mode::Development | Mode::Test => format!("{error:?}\n"),
    };
    let mut res = (StatusCode::INTERNAL_SERVER_ERROR, body).into_response();
    failure::mark_unreported(&mut res, error);
    res
}

/// Puts `$item`, a trait for route handler fns, under the
/// `on_unimplemented` diagnostic every handler's error shares, with
/// `$message` as its headline. See [`__page_fn_diagnostic!`](crate::__page_fn_diagnostic).
#[doc(hidden)]
#[macro_export]
macro_rules! __route_fn_diagnostic {
    ($message:literal, $item:item) => {
        #[diagnostic::on_unimplemented(
            message = $message,
            label = "this route handler fn has the wrong signature",
            note = "a route.rs exports `pub fn get() -> impl IntoResponse`, `pub fn get(req: next::Request) -> impl IntoResponse` or `pub fn get(req: next::Request, params: Params) -> impl IntoResponse`, any of which may be an `async fn`; `head`, `post`, `put`, `patch`, `delete` and `options` take the same",
            note = "`Params` is the one in the route's folder module: `use super::Params;`",
            note = "it returns an `http::Response`, `next::Json`, a `String`, a `&'static str`, a `StatusCode`, or a `(StatusCode, _)` of one of them",
            note = "a handler that can fail returns `next::Result<impl IntoResponse>` instead"
        )]
        $item
    };
}

/// What a route handler fn returns: a response, `next::Result` of one, or a
/// future of either. `Marker` keeps the impls apart.
pub trait IntoHandlerOutput<Marker> {
    /// Its response, to be awaited.
    fn into_future(self) -> HandlerFuture;
}

impl<R: IntoResponse> IntoHandlerOutput<Ready> for R {
    fn into_future(self) -> HandlerFuture {
        Box::pin(std::future::ready(Ok(self.into_response())))
    }
}

impl<R: IntoResponse> IntoHandlerOutput<Fallible> for Result<R, Error> {
    fn into_future(self) -> HandlerFuture {
        Box::pin(std::future::ready(self.map(IntoResponse::into_response)))
    }
}

impl<F, R> IntoHandlerOutput<Awaited> for F
where
    F: Future<Output = R> + Send + 'static,
    R: IntoResponse,
{
    fn into_future(self) -> HandlerFuture {
        Box::pin(async move { Ok(self.await.into_response()) })
    }
}

impl<F, R> IntoHandlerOutput<AwaitedFallible> for F
where
    F: Future<Output = Result<R, Error>> + Send + 'static,
    R: IntoResponse,
{
    fn into_future(self) -> HandlerFuture {
        Box::pin(async move { self.await.map(IntoResponse::into_response) })
    }
}

/// What the generated code finds for a method a route.rs doesn't export:
/// the optional export's default (ADR-0004).
#[doc(hidden)]
#[derive(Clone, Copy)]
pub struct NoHandler;

/// The default for each method that a route.rs's own exports shadow: the
/// generated code globs this module in, then the route.rs module in an
/// inner block.
#[doc(hidden)]
#[allow(non_upper_case_globals)]
pub mod no_handlers {
    use super::NoHandler;

    /// No `get` export.
    pub const get: NoHandler = NoHandler;
    /// No `head` export.
    pub const head: NoHandler = NoHandler;
    /// No `post` export.
    pub const post: NoHandler = NoHandler;
    /// No `put` export.
    pub const put: NoHandler = NoHandler;
    /// No `patch` export.
    pub const patch: NoHandler = NoHandler;
    /// No `delete` export.
    pub const delete: NoHandler = NoHandler;
    /// No `options` export.
    pub const options: NoHandler = NoHandler;
}

/// Marks the impl for a handler that takes nothing.
#[doc(hidden)]
pub struct WithoutRequest;

/// Marks the impl for a handler that takes the [`Request`].
#[doc(hidden)]
pub struct WithRequest;

/// Marks the impl for a handler that takes the [`Request`] and its
/// Segment's `Params`.
#[doc(hidden)]
pub struct WithRequestAndParams;

crate::__route_fn_diagnostic! {
    "`{Self}` isn't a route handler fn that next.rs can call",
    /// A route handler fn: `get()`, `get(req)` or `get(req, params)`, sync or
    /// async, or [`NoHandler`] for a method route.rs doesn't export. `Args`
    /// tells the impls apart and is always inferred.
    pub trait HandlerFn<Params, Args> {
        /// The fn with its params, ready to be called with the request:
        /// `None` if there's no such export.
        fn handler(self, params: Params) -> Option<HandlerCall>;
    }
}

impl<P> HandlerFn<P, NoHandler> for NoHandler {
    fn handler(self, _: P) -> Option<HandlerCall> {
        None
    }
}

impl<F, P, O, M> HandlerFn<P, (WithoutRequest, M)> for F
where
    F: FnOnce() -> O + Send + 'static,
    O: IntoHandlerOutput<M>,
{
    fn handler(self, _: P) -> Option<HandlerCall> {
        Some(Box::new(move |_| self().into_future()))
    }
}

impl<F, P, O, M> HandlerFn<P, (WithRequest, M)> for F
where
    F: FnOnce(Request) -> O + Send + 'static,
    O: IntoHandlerOutput<M>,
{
    fn handler(self, _: P) -> Option<HandlerCall> {
        Some(Box::new(move |req| self(req).into_future()))
    }
}

impl<F, P, O, M> HandlerFn<P, (WithRequestAndParams, M)> for F
where
    F: FnOnce(Request, P) -> O + Send + 'static,
    P: Send + 'static,
    O: IntoHandlerOutput<M>,
{
    fn handler(self, params: P) -> Option<HandlerCall> {
        Some(Box::new(move |req| self(req, params).into_future()))
    }
}

/// Declares the module `$name` for a route.rs whose Segment's `Params` type
/// is `$params`: a module per method, whose `call` calls that method's fn
/// through [`HandlerFn`] under a trait whose `on_unimplemented` message is
/// the method's `$message`, which names the file, and a `handler` fn that
/// builds the [`RouteHandler`] for a request's params.
///
/// Each method's export is optional, so `handler` finds it by block-scoped
/// glob shadowing (ADR-0004): [`no_handlers`] in an outer block, then the
/// route.rs module, `super::route`, in an inner one.
#[doc(hidden)]
#[macro_export]
macro_rules! __route_fn {
    ($name:ident, $params:ty, $($method:ident: $message:literal),* $(,)?) => {
        #[doc(hidden)]
        pub mod $name {
            /// The route's Segment's `Params`.
            type __Params = $params;

            $(
                #[doc(hidden)]
                pub mod $method {
                    $crate::__route_fn_diagnostic! {
                        $message,
                        pub trait Handler<A>: $crate::__private::HandlerFn<super::__Params, A> {}
                    }

                    impl<F: $crate::__private::HandlerFn<super::__Params, A>, A> Handler<A> for F {}

                    /// The fn with its params: `None` if route.rs doesn't
                    /// export it.
                    pub fn call<F: Handler<A>, A>(
                        handler: F,
                        params: super::__Params,
                    ) -> ::core::option::Option<$crate::__private::HandlerCall> {
                        $crate::__private::HandlerFn::handler(handler, params)
                    }
                }
            )*

            /// The route handler for a request with `params`.
            pub fn handler(params: __Params) -> $crate::__private::RouteHandler {
                $crate::__private::RouteHandler::new()
                $(
                    .method(
                        ::core::stringify!($method),
                        $method::call(
                            {
                                #[allow(unused_imports)]
                                use $crate::__private::no_handlers::*;
                                {
                                    #[allow(unused_imports)]
                                    use super::route::*;
                                    $method
                                }
                            },
                            ::core::clone::Clone::clone(&params),
                        ),
                    )
                )*
            }
        }
    };
}
