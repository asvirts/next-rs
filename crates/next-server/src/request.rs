//! Request reads: the ambient async fns that read the request being
//! answered, and the one hook they all go through.

use std::fmt;
use std::future::Future;
use std::panic::Location;
use std::pin::Pin;
use std::task::{Context, Poll};

use http::{HeaderMap, Method, Uri};

use crate::context::{self, NoRequestContext};
use crate::query::Query;

/// The head of the request being answered, which Request reads read.
#[derive(Debug)]
pub(crate) struct RequestHead {
    // Read by the Request reads still to come, with `headers`.
    #[allow(dead_code)]
    pub method: Method,
    pub uri: Uri,
    #[allow(dead_code)]
    pub headers: HeaderMap,
}

/// The URL's query, decoded, as a page, layout, component or `metadata`
/// export sees it: `next::search_params().await?.get("q")`. Outside a
/// request it returns `Err(NoRequestContext)`; it never panics.
///
/// It's async, as Next's `searchParams` is, so that code using it won't
/// change when prerendering starts treating a Request read as dynamic.
#[track_caller]
pub fn search_params() -> impl Future<Output = Result<Query, NoRequestContext>> + Send + 'static {
    read(|head| Query::from(head.uri.query().unwrap_or("")))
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
