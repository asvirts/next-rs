//! The response body.

use std::convert::Infallible;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};

use bytes::Bytes;
use futures_core::Stream;
use http_body::{Frame, SizeHint};

use crate::context::{self, RequestContext};

/// The body of every response the server core produces, and of the
/// `http::Response` a route handler returns.
///
/// It's a stream of chunks. Most responses are one chunk, with a known
/// length. A page with Suspense boundaries still pending when its Shell was
/// ready streams: the Shell first, then each boundary's content as it
/// finishes, rendered as the body is polled. Dropping the body drops the
/// render.
///
/// A route handler makes one from a string, bytes or `()` with `.into()`,
/// or streams one with [`Body::from_stream`].
#[derive(Default)]
pub struct Body {
    inner: Inner,
    /// The request's span, entered while the body is polled and closed once
    /// it has ended. Boxed, as most bodies have none.
    span: Option<Box<tracing::Span>>,
}

enum Inner {
    Full(Option<Bytes>),
    Stream(Box<dyn Chunks>),
}

impl Inner {
    fn poll_chunk(&mut self, cx: &mut Context<'_>) -> Poll<Option<Bytes>> {
        match self {
            Inner::Full(chunk) => Poll::Ready(chunk.take()),
            Inner::Stream(chunks) => {
                let next = std::task::ready!(chunks.poll_chunk(cx));
                if next.is_none() {
                    // Drop the render as soon as it's done.
                    *self = Inner::Full(None);
                }
                Poll::Ready(next)
            }
        }
    }
}

impl Default for Inner {
    fn default() -> Self {
        Inner::Full(None)
    }
}

/// A body whose chunks are produced as it's polled.
pub(crate) trait Chunks: Send + Sync {
    /// The next chunk, or `None` once there are no more.
    fn poll_chunk(&mut self, cx: &mut Context<'_>) -> Poll<Option<Bytes>>;
}

impl Body {
    /// A body of one chunk.
    pub fn full(chunk: impl Into<Bytes>) -> Self {
        let chunk = chunk.into();
        Self {
            inner: Inner::Full((!chunk.is_empty()).then_some(chunk)),
            span: None,
        }
    }

    /// An empty body.
    pub fn empty() -> Self {
        Self::default()
    }

    /// A body that streams `chunks`.
    pub(crate) fn stream(chunks: impl Chunks + 'static) -> Self {
        Self {
            inner: Inner::Stream(Box::new(chunks)),
            span: None,
        }
    }

    /// This body inside `span`, the request's: entered while the body is
    /// polled, and kept open until it has ended.
    pub(crate) fn in_span(mut self, span: tracing::Span) -> Self {
        if !http_body::Body::is_end_stream(&self) {
            self.span = Some(Box::new(span));
        }
        self
    }

    /// A body that sends each chunk `stream` yields as it's ready, so a long
    /// export or a model's completion starts arriving at once:
    ///
    /// ```ignore
    /// pub async fn get() -> http::Response<next::Body> {
    ///     http::Response::new(next::Body::from_stream(lines()))
    /// }
    /// ```
    ///
    /// The stream is polled as the body is, after the handler has returned,
    /// with the request's context installed, so `next::env` and the Request
    /// reads still work inside it. An empty chunk is skipped. Dropping the
    /// body drops the stream.
    pub fn from_stream<S>(stream: S) -> Self
    where
        S: Stream + Send + 'static,
        S::Item: Into<Bytes>,
    {
        Self::stream(FromStream {
            ctx: context::current(),
            stream: Mutex::new(Box::pin(stream)),
        })
    }
}

/// A [`Body::from_stream`]'s stream, with the context of the request that
/// made it.
struct FromStream<S> {
    ctx: Option<Arc<RequestContext>>,
    /// In a mutex only so that the body is `Sync`.
    stream: Mutex<Pin<Box<S>>>,
}

impl<S> Chunks for FromStream<S>
where
    S: Stream + Send,
    S::Item: Into<Bytes>,
{
    fn poll_chunk(&mut self, cx: &mut Context<'_>) -> Poll<Option<Bytes>> {
        let _context = self.ctx.as_ref().map(context::enter);
        let stream = self.stream.get_mut().unwrap_or_else(|e| e.into_inner());
        loop {
            match std::task::ready!(stream.as_mut().poll_next(cx)) {
                None => return Poll::Ready(None),
                Some(chunk) => {
                    let chunk = chunk.into();
                    if !chunk.is_empty() {
                        return Poll::Ready(Some(chunk));
                    }
                }
            }
        }
    }
}

impl From<Bytes> for Body {
    fn from(bytes: Bytes) -> Self {
        Self::full(bytes)
    }
}

impl From<Vec<u8>> for Body {
    fn from(bytes: Vec<u8>) -> Self {
        Self::full(bytes)
    }
}

impl From<&'static [u8]> for Body {
    fn from(bytes: &'static [u8]) -> Self {
        Self::full(bytes)
    }
}

impl From<String> for Body {
    fn from(text: String) -> Self {
        Self::full(text)
    }
}

impl From<&'static str> for Body {
    fn from(text: &'static str) -> Self {
        Self::full(text)
    }
}

/// An empty body, for a response such as a 204.
impl From<()> for Body {
    fn from((): ()) -> Self {
        Self::empty()
    }
}

impl std::fmt::Debug for Body {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.inner {
            Inner::Full(chunk) => f.debug_struct("Body").field("chunk", chunk).finish(),
            Inner::Stream(_) => f.debug_struct("Body").finish_non_exhaustive(),
        }
    }
}

impl http_body::Body for Body {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        let this = &mut *self;
        let next = {
            let _span = this.span.as_deref().map(tracing::Span::enter);
            this.inner.poll_chunk(cx)
        };
        if matches!(this.inner, Inner::Full(None)) {
            // The response has been sent: its span closes.
            this.span = None;
        }
        next.map(|next| next.map(|c| Ok(Frame::data(c))))
    }

    fn is_end_stream(&self) -> bool {
        matches!(self.inner, Inner::Full(None))
    }

    fn size_hint(&self) -> SizeHint {
        match &self.inner {
            Inner::Full(chunk) => {
                SizeHint::with_exact(chunk.as_ref().map_or(0, |c| c.len() as u64))
            }
            // Unknown, so HTTP/1.1 sends it chunked.
            Inner::Stream(_) => SizeHint::default(),
        }
    }
}
