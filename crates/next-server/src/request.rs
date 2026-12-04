//! Request reads: the ambient async fns that read the request being
//! answered, and the one hook they all go through.

use std::fmt;
use std::future::Future;
use std::panic::Location;
use std::pin::Pin;
use std::task::{Context, Poll};

use crate::context::{self, NoRequestContext};
use crate::head::{Cookies, Headers, RequestHead};
use crate::query::Query;

/// The URL's query, decoded, as a page, layout, component or `metadata`
/// export sees it: `next::search_params().await?.get("q")`. Outside a
/// request it returns `Err(NoRequestContext)`; it never panics.
///
/// It's async, as Next's `searchParams` is, so that code using it won't
/// change when prerendering starts treating a Request read as dynamic.
#[track_caller]
pub fn search_params() -> impl Future<Output = Result<Query, NoRequestContext>> + Send + 'static {
    read(RequestHead::search_params)
}

/// The request's cookies, as a page, layout, component, `metadata` export
/// or route handler sees them: `next::cookies().await?.get("session")`.
/// They're the ones the request sent, with the changes a route handler has
/// made with [`Cookies::set`] and [`Cookies::delete`], which only a route
/// handler can call. Outside a request it returns `Err(NoRequestContext)`;
/// it never panics.
#[track_caller]
pub fn cookies() -> impl Future<Output = Result<Cookies, NoRequestContext>> + Send + 'static {
    read(|head| match context::current() {
        Some(ctx) => head.cookies().with_changes(ctx.cookie_changes.clone()),
        None => head.cookies().clone(),
    })
}

/// The request's headers, read-only, as a page, layout, component or
/// `metadata` export sees them:
/// `next::headers().await?.get("accept-language")`. Outside a request it
/// returns `Err(NoRequestContext)`; it never panics.
#[track_caller]
pub fn headers() -> impl Future<Output = Result<Headers, NoRequestContext>> + Send + 'static {
    read(|head| head.headers().clone())
}

/// The value of type `T` middleware handed on with
/// [`Middleware::with`](crate::Middleware::with), as a page, layout,
/// component, `metadata` export or route handler sees it:
/// `next::request_ext::<User>().await?`. `Ok(None)` when middleware didn't
/// hand one on, or didn't run. Outside a request it returns
/// `Err(NoRequestContext)`; it never panics.
///
/// Middleware resolves something once, such as the signed-in user, and
/// everything that answers the request reads it as a typed value, rather
/// than parsing a header.
#[track_caller]
pub fn request_ext<T: Clone + Send + Sync + 'static>()
-> impl Future<Output = Result<Option<T>, NoRequestContext>> + Send + 'static {
    read(|head| head.extensions().get::<T>().cloned())
}

/// Says that the code calling it renders for each request: it reads nothing,
/// and resolves at once inside a request. Once pages prerender, a component
/// that awaits it, say before it reads the clock, is never frozen at build
/// time. Outside a request it returns `Err(NoRequestContext)`; it never
/// panics.
#[track_caller]
pub fn connection() -> impl Future<Output = Result<(), NoRequestContext>> + Send + 'static {
    read(|_| ())
}

/// The hook every Request read goes through, with the place in the app's
/// code it was called from.
///
/// It resolves at once with what `read` makes of the request's head. It is
/// the one place that can later make a read pend during a prerender and
/// record why and where (ADR-0014), without touching the Request reads.
#[track_caller]
pub(crate) fn read<T, F>(read: F) -> RequestRead<F>
where
    F: FnOnce(&RequestHead) -> T + Unpin,
{
    RequestRead {
        read: Some(read),
        caller: Location::caller(),
    }
}

/// The future a Request read returns.
pub(crate) struct RequestRead<F> {
    read: Option<F>,
    /// The call site of the Request read.
    caller: &'static Location<'static>,
}

impl<F> fmt::Debug for RequestRead<F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RequestRead")
            .field("caller", &self.caller)
            .finish_non_exhaustive()
    }
}

impl<T, F> Future for RequestRead<F>
where
    F: FnOnce(&RequestHead) -> T + Unpin,
{
    type Output = Result<T, NoRequestContext>;

    fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Self::Output> {
        let read = self
            .read
            .take()
            .expect("a Request read is polled after it finished");
        let ctx = context::current().ok_or(NoRequestContext)?;
        let head = ctx.request.as_ref().ok_or(NoRequestContext)?;
        Poll::Ready(Ok(read(head)))
    }
}
