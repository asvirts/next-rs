//! The poll-scoped request context.
//!
//! Each request future is wrapped in [`WithContext`], which installs the
//! request's context in a thread-local for the length of every poll and
//! removes it afterwards. Code running inside the request, however deeply
//! nested, reaches it ambiently, on any executor, without task-locals.

use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use crate::head::RequestHead;
use crate::instrumentation::OnRequestError;
use crate::set_cookie::CookieChanges;
use crate::{Mode, Platform};

/// What a request carries ambiently.
#[derive(Debug)]
pub(crate) struct RequestContext {
    pub platform: Platform,
    pub mode: Mode,
    /// The request's head, which Request reads read. `None` when there's a
    /// Platform but no request, as under [`with_platform`].
    pub request: Option<RequestHead>,
    /// The cookies set and deleted so far, and whether they may be set
    /// where the request is now: only while a route handler runs.
    pub cookie_changes: Arc<CookieChanges>,
    /// The pattern of the route the request is for, such as `/blog/[slug]`:
    /// `/_not-found` when no page or route handler matches its URL, and
    /// empty outside a request.
    pub route: &'static str,
    /// The app's `on_request_error`, which every failure in the request is
    /// given to.
    pub on_request_error: Option<OnRequestError>,
    /// The request's `request` span, which the router records its route on.
    pub span: tracing::Span,
}

impl RequestContext {
    /// The context of a request for nothing, which only carries the
    /// Platform, as under [`with_platform`].
    pub(crate) fn platform_only(platform: Platform, mode: Mode) -> Self {
        Self {
            platform,
            mode,
            request: None,
            cookie_changes: Arc::default(),
            route: "",
            on_request_error: None,
            span: tracing::Span::none(),
        }
    }

    /// This context for the request with `head` in place of its own, as
    /// middleware passes it on, for the route `route`. Cookie changes are the
    /// request's, so they're shared, and so is its span.
    pub(crate) fn with_head(&self, head: RequestHead, route: &'static str) -> Self {
        Self {
            platform: self.platform.clone(),
            mode: self.mode,
            request: Some(head),
            cookie_changes: self.cookie_changes.clone(),
            route,
            on_request_error: self.on_request_error,
            span: self.span.clone(),
        }
    }
}

thread_local! {
    static CURRENT: RefCell<Option<Arc<RequestContext>>> = const { RefCell::new(None) };
}

/// Returned by ambient functions such as [`platform`] when they're called
/// outside a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoRequestContext;

impl std::fmt::Display for NoRequestContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("called outside a next.rs request")
    }
}

impl std::error::Error for NoRequestContext {}

/// The current request's Platform. Outside a request this returns
/// `Err(NoRequestContext)`; it never panics.
pub fn platform() -> Result<Platform, NoRequestContext> {
    CURRENT
        .with(|c| c.borrow().as_ref().map(|ctx| ctx.platform.clone()))
        .ok_or(NoRequestContext)
}

/// The environment variable `name`, read from the current request's Env
/// Capability: `Ok(None)` when it isn't set. Outside a request this returns
/// `Err(NoRequestContext)`; it never panics.
pub fn env(name: &str) -> Result<Option<String>, NoRequestContext> {
    CURRENT
        .with(|c| c.borrow().as_ref().map(|ctx| ctx.platform.env().var(name)))
        .ok_or(NoRequestContext)
}

/// Runs `fut` with `platform` installed ambiently, as though it were a request
/// in `mode`: during every poll, [`platform`] returns it. Adapters don't need
/// this, because [`AppService`](crate::AppService) installs the context for
/// each request; it is for code that runs outside one, such as tests.
pub fn with_platform<F: Future>(
    platform: Platform,
    mode: Mode,
    fut: F,
) -> impl Future<Output = F::Output> {
    WithContext::new(Arc::new(RequestContext::platform_only(platform, mode)), fut)
}

/// A future that runs with a request context installed during every poll.
pub(crate) struct WithContext<F> {
    ctx: Arc<RequestContext>,
    fut: Pin<Box<F>>,
}

impl<F> WithContext<F> {
    pub fn new(ctx: Arc<RequestContext>, fut: F) -> Self {
        Self {
            ctx,
            fut: Box::pin(fut),
        }
    }
}

/// The request context installed for this poll, if any.
pub(crate) fn current() -> Option<Arc<RequestContext>> {
    CURRENT.with(|c| c.borrow().clone())
}

/// The pattern of the route the current request is for, such as
/// `/blog/[slug]`: empty outside a request.
pub(crate) fn route() -> &'static str {
    current().map_or("", |ctx| ctx.route)
}

/// Installs `ctx` until the returned guard drops, for the length of one
/// poll: of the request future, or of a streamed body, which renders the
/// rest of the page after the request future has returned.
pub(crate) fn enter(ctx: &Arc<RequestContext>) -> Restore {
    // In production, `{error}` shows only the error's digest (ADR-0006).
    let redacted = next_view::__set_redacted(ctx.mode == Mode::Production);
    Restore {
        context: CURRENT.with(|c| c.borrow_mut().replace(ctx.clone())),
        redacted,
    }
}

/// Restores the previous context when a poll ends, even if it panics: the
/// request context, and whether `next::Error`'s `Display` is redacted.
pub(crate) struct Restore {
    context: Option<Arc<RequestContext>>,
    redacted: bool,
}

impl Drop for Restore {
    fn drop(&mut self) {
        let previous = self.context.take();
        CURRENT.with(|c| *c.borrow_mut() = previous);
        next_view::__set_redacted(self.redacted);
    }
}

impl<F: Future> Future for WithContext<F> {
    type Output = F::Output;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<F::Output> {
        let _restore = enter(&self.ctx);
        self.fut.as_mut().poll(cx)
    }
}
