//! The app and its `tower::Service`.

use std::convert::Infallible;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use http::{Request, Response};
use next_view::{AnyView, Error};

use crate::config::AppConfig;
use crate::context::{RequestContext, WithContext};
use crate::head::{RequestHead, RequestKind};
use crate::router::{self, Page};
use crate::{Body, Platform};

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

/// An app's pages, as generated from its `app/` folder by `next::app!()`. An
/// Adapter serves it with [`App::service`].
#[derive(Clone)]
pub struct App {
    find: fn(&str) -> Option<Page>,
    unmatched: Option<fn() -> Page>,
    global_error: Option<fn(Error) -> AnyView>,
    config: AppConfig,
}

impl App {
    /// An app whose pages `find` looks up by encoded request path. The
    /// generated `__next_app()` passes one built on `Route::parse`, so the
    /// server and the app's `Route` can never disagree about a path.
    pub fn new(find: fn(&str) -> Option<Page>) -> Self {
        Self {
            find,
            unmatched: None,
            global_error: None,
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

    /// The `tower::Service` that serves this app on `platform`.
    pub fn service(self, platform: Platform, mode: Mode) -> AppService {
        AppService {
            app: self,
            platform,
            mode,
        }
    }

    pub(crate) fn find(&self, path: &str) -> Option<Page> {
        (self.find)(path)
    }

    pub(crate) fn unmatched(&self) -> Option<Page> {
        self.unmatched.map(|unmatched| unmatched())
    }

    pub(crate) fn global_error(&self) -> Option<fn(Error) -> AnyView> {
        self.global_error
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

impl<B> tower_service::Service<Request<B>> for AppService {
    type Response = Response<Body>;
    type Error = Infallible;
    type Future = ResponseFuture;

    fn poll_ready(&mut self, _: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, req: Request<B>) -> ResponseFuture {
        let app = self.app.clone();
        // The body isn't read yet: pages answer only GET and HEAD.
        let (parts, _) = req.into_parts();
        let method = parts.method.clone();
        let uri = parts.uri.clone();
        let ctx = Arc::new(RequestContext {
            platform: self.platform.clone(),
            mode: self.mode,
            // Every request is a Document until route handlers, actions and
            // the client router send the other kinds.
            request: Some(RequestHead::from_parts(parts, RequestKind::Document)),
        });
        let platform = self.platform.clone();
        let mode = self.mode;
        Box::pin(WithContext::new(ctx, async move {
            Ok(router::handle(&app, platform.files(), mode, &method, &uri).await)
        }))
    }
}
