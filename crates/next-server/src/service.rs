//! The app and its `tower::Service`.

use std::convert::Infallible;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use bytes::Bytes;
use http::{Request, Response};
use next_view::{AnyView, Error};
use tracing::Instrument;

use crate::config::AppConfig;
use crate::context::{RequestContext, WithContext};
use crate::head::{RequestHead, RequestKind};
use crate::instrumentation::{ErrorContext, InitFuture, Instrumentation, ReportFuture};
use crate::middleware::{AppMiddleware, MiddlewareFuture};
use crate::router::{self, Matched, Page};
use crate::{Body, Platform, handler};

/// How the app is being run. The generated entry crate fixes it, so a
/// production binary can never behave as a dev one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Under `cargo next dev`.
    Development,
    /// A production build, under `cargo next start` or deployed.
    Production,
    /// Under `next-test`.
    Test,
}

/// An app's pages and route handlers, as generated from its `app/` folder by
/// `next::app!()`. An Adapter serves it with [`App::service`].
#[derive(Clone)]
pub struct App {
    find: fn(&str) -> Option<Matched>,
    unmatched: Option<fn() -> Page>,
    global_error: Option<fn(Error) -> AnyView>,
    middleware: Option<AppMiddleware>,
    instrumentation: Option<Instrumentation>,
    config: AppConfig,
}

impl App {
    /// An app whose pages and route handlers `find` looks up by encoded
    /// request path. The generated `__next_app()` passes one that matches
    /// both kinds together, in Next's order, with the same patterns as
    /// `Route::parse`, so the server and the app's `Route` can never disagree
    /// about a page's path.
    pub fn new(find: fn(&str) -> Option<Matched>) -> Self {
        Self {
            find,
            unmatched: None,
            global_error: None,
            middleware: None,
            instrumentation: None,
            config: AppConfig::DEFAULT,
        }
    }

    /// This app with the App config values build.rs compiled in from
    /// `next.toml`. The generated `__next_app()` passes the same values the
    /// app's `Route` writes its paths with, so the two always agree.
    #[doc(hidden)]
    pub fn with_config(mut self, config: AppConfig) -> Self {
        self.config = config;
        self
    }

    /// This app with its own 404 for URLs no page matches: `unmatched` builds
    /// the page they render, with a 404, in place of the built-in 404. The
    /// generated `__next_app()` passes one when `app/layout.rs` and
    /// `app/not_found.rs` both exist: the root not_found.rs inside the root
    /// layout.
    pub fn with_unmatched(mut self, unmatched: fn() -> Page) -> Self {
        self.unmatched = Some(unmatched);
        self
    }

    /// This app with a last-resort error page: `global_error` renders a
    /// failure that no Error boundary caught, including a root layout's own,
    /// as the whole document, in place of the built-in 500. The generated
    /// `__next_app()` passes one that calls `app/global_error.rs`.
    ///
    /// It isn't given NotFound or a Redirect, and if its own view fails, the
    /// built-in 500 shows that failure instead.
    pub fn with_global_error(mut self, global_error: fn(Error) -> AnyView) -> Self {
        self.global_error = Some(global_error);
        self
    }

    /// This app with middleware: `call` runs before routing on each request
    /// whose path a pattern of `matcher` matches, or on every request
    /// without one, except for `public/` files and framework paths
    /// (`/_next/…`). The generated `__next_app()` passes one that calls
    /// `middleware.rs`'s `middleware`, with its `MATCHER`, which build.rs has
    /// checked.
    ///
    /// # Panics
    ///
    /// If a pattern of `matcher` isn't a valid path pattern.
    #[doc(hidden)]
    pub fn with_middleware(
        mut self,
        call: fn(RequestHead) -> MiddlewareFuture,
        matcher: Option<&[&str]>,
    ) -> Self {
        self.middleware = Some(AppMiddleware::new(call, matcher));
        self
    }

    /// This app without its middleware, so a test can compare what the app
    /// serves with and without it.
    #[doc(hidden)]
    pub fn without_middleware(mut self) -> Self {
        self.middleware = None;
        self
    }

    /// This app with the hooks of its `instrumentation.rs`: `init`, which
    /// [`App::init`] runs, and `on_request_error`, which every failure in a
    /// request is given to. Each returns `None` when instrumentation.rs
    /// doesn't export it. The generated `__next_app()` passes them.
    #[doc(hidden)]
    pub fn with_instrumentation(
        mut self,
        init: fn() -> Option<InitFuture>,
        on_request_error: for<'a> fn(
            &'a Error,
            &'a RequestHead,
            &'a ErrorContext,
        ) -> Option<ReportFuture<'a>>,
    ) -> Self {
        self.instrumentation = Some(Instrumentation {
            init,
            on_request_error,
        });
        self
    }

    /// Runs the `init` of the app's `instrumentation.rs`, if it exports one,
    /// with `platform` installed ambiently in `mode` and no request. An
    /// Adapter calls it once, before it serves the first request, and stops
    /// if it fails; `init` may install the app's `tracing` subscriber.
    pub async fn init(&self, platform: Platform, mode: Mode) -> Result<(), Error> {
        match &self.instrumentation {
            Some(instrumentation) => instrumentation.init(platform, mode).await,
            None => Ok(()),
        }
    }

    /// Whether the app has an `instrumentation.rs`, whose `init`
    /// [`App::init`] runs.
    #[doc(hidden)]
    pub fn has_instrumentation(&self) -> bool {
        self.instrumentation.is_some()
    }

    /// The `tower::Service` that serves this app on `platform`.
    pub fn service(self, platform: Platform, mode: Mode) -> AppService {
        AppService {
            app: self,
            platform,
            mode,
        }
    }

    pub(crate) fn find(&self, path: &str) -> Option<Matched> {
        (self.find)(path)
    }

    pub(crate) fn unmatched(&self) -> Option<Page> {
        self.unmatched.map(|unmatched| unmatched())
    }

    pub(crate) fn global_error(&self) -> Option<fn(Error) -> AnyView> {
        self.global_error
    }

    pub(crate) fn middleware(&self) -> Option<&AppMiddleware> {
        self.middleware.as_ref()
    }

    pub(crate) fn config(&self) -> &AppConfig {
        &self.config
    }
}

impl std::fmt::Debug for App {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("App").finish_non_exhaustive()
    }
}

/// The app as a `tower::Service`. Cheap to clone.
#[derive(Clone, Debug)]
pub struct AppService {
    app: App,
    platform: Platform,
    mode: Mode,
}

/// The future an [`AppService`] returns.
pub type ResponseFuture = Pin<Box<dyn Future<Output = Result<Response<Body>, Infallible>> + Send>>;

/// The service takes any request body an Adapter has: hyper's, the Vercel
/// runtime's or a Worker's, so long as it's `Send` with chunks that convert
/// into `Bytes`. Only a route handler reads it.
impl<B> tower_service::Service<Request<B>> for AppService
where
    B: http_body::Body + Send + 'static,
    B::Data: Into<Bytes>,
    B::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
{
    type Response = Response<Body>;
    type Error = Infallible;
    type Future = ResponseFuture;

    fn poll_ready(&mut self, _: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, req: Request<B>) -> ResponseFuture {
        let app = self.app.clone();
        let (parts, body) = req.into_parts();
        // Matching only parses the path; nothing runs until the router says.
        let matched = app.find(parts.uri.path());
        // Actions and the client router send the other kinds later.
        let kind = match matched {
            Some(Matched::RouteHandler(_)) => RequestKind::RouteHandler,
            Some(Matched::Page(_)) | None => RequestKind::Document,
        };
        // Named and with fields as OpenTelemetry's HTTP conventions have
        // them. The route is recorded once the request is routed, and the
        // status once the response's head is ready; the span stays open
        // until its body has ended.
        let span = tracing::info_span!(
            target: "next",
            "request",
            http.request.method = %parts.method,
            url.path = parts.uri.path(),
            http.route = tracing::field::Empty,
            http.response.status_code = tracing::field::Empty,
        );
        let head = RequestHead::from_parts(parts, kind).with_base_path(app.config().base_path);
        let req = handler::Request::new(head.clone(), body);
        let ctx = Arc::new(RequestContext {
            platform: self.platform.clone(),
            mode: self.mode,
            request: Some(head),
            cookie_changes: Arc::default(),
            route: router::route_of(matched.as_ref()),
            on_request_error: app.instrumentation.map(|i| i.on_request_error),
            span: span.clone(),
        });
        let platform = self.platform.clone();
        let mode = self.mode;
        let respond =
            async move { router::handle(&app, platform.files(), mode, req, matched).await }
                .instrument(span.clone());
        Box::pin(WithContext::new(ctx, async move {
            let res = respond.await;
            span.record("http.response.status_code", res.status().as_u16());
            Ok(res.map(|body| body.in_span(span)))
        }))
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use http_body::Body as _;
    use tower_service::Service;

    use super::*;
    use crate::capability::{BoxFuture, Clock, Env};
    use crate::{IntoResponse, RouteHandler, context};

    struct NoClock;

    impl Clock for NoClock {
        fn now(&self) -> SystemTime {
            SystemTime::UNIX_EPOCH
        }

        fn sleep(&self, _: Duration) -> BoxFuture<'static, ()> {
            Box::pin(std::future::pending())
        }
    }

    struct NoEnv;

    impl Env for NoEnv {
        fn var(&self, _: &str) -> Option<String> {
            None
        }
    }

    /// The kind of the request the context holds, as a page or handler reads
    /// it.
    fn kind() -> String {
        let ctx = context::current().expect("a request context");
        format!("{:?}", ctx.request.as_ref().expect("a request").kind())
    }

    /// `/page` is a page and `/handler` a route handler; each answers the
    /// kind of its request.
    fn find(path: &str) -> Option<Matched> {
        match path {
            "/page" => Some(Matched::Page(Page::new(|_| AnyView::new(kind())))),
            "/handler" => Some(Matched::RouteHandler(RouteHandler::new().method(
                "get",
                Some(Box::new(|_| {
                    Box::pin(async { Ok(kind().into_response()) }) as handler::HandlerFuture
                })),
            ))),
            _ => None,
        }
    }

    /// The body `path` answers, polled to the end on this thread.
    fn get(path: &str) -> String {
        serve(App::new(find), path)
    }

    /// The body `app` answers for `path`.
    fn serve(app: App, path: &str) -> String {
        let platform = Platform::builder(NoClock, NoEnv).build();
        let mut service = app.service(platform, Mode::Test);
        let req = Request::get(path).body(Body::empty()).unwrap();
        let mut cx = Context::from_waker(std::task::Waker::noop());
        let mut fut = service.call(req);
        let res = loop {
            if let Poll::Ready(res) = fut.as_mut().poll(&mut cx) {
                break res.unwrap();
            }
        };
        let mut body = Box::pin(res.into_body());
        let mut out = Vec::new();
        while let Poll::Ready(Some(frame)) = body.as_mut().poll_frame(&mut cx) {
            out.extend_from_slice(&frame.unwrap().into_data().unwrap());
        }
        String::from_utf8(out).unwrap()
    }

    /// Middleware that rewrites `/to-handler` to `/handler` and `/to-page`
    /// to `/page`.
    fn rewrite(req: RequestHead) -> crate::middleware::MiddlewareFuture {
        let target = match req.path() {
            "/to-handler" => "/handler",
            "/to-page" => "/page",
            _ => return Box::pin(async { Ok(crate::Middleware::next()) }),
        };
        Box::pin(async move { Ok(crate::Middleware::rewrite(target)) })
    }

    #[test]
    fn a_rewrite_keeps_the_kind_of_the_url_as_it_was_sent() {
        let app = || App::new(find).with_middleware(rewrite, None);
        assert_eq!(serve(app(), "/to-handler"), "Document");
        assert_eq!(serve(app(), "/handler"), "RouteHandler");
        assert!(serve(app(), "/to-page").contains("Document"));
    }

    #[test]
    fn a_page_request_is_a_document_and_a_handler_request_a_route_handler() {
        assert!(get("/page").contains("Document"), "{}", get("/page"));
        assert_eq!(get("/handler"), "RouteHandler");
    }
}
