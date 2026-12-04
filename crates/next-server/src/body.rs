//! The response body.

use std::convert::Infallible;
use std::pin::Pin;
use std::task::{Context, Poll};

use bytes::Bytes;
use http_body::{Frame, SizeHint};

/// The body of every response the server core produces.
///
/// It's a stream of chunks. Most responses are one chunk, with a known
/// length. A page with Suspense boundaries still pending when its Shell was
/// ready streams: the Shell first, then each boundary's content as it
/// finishes, rendered as the body is polled. Dropping the body drops the
/// render.
#[derive(Default)]
pub struct Body {
    inner: Inner,
}

enum Inner {
    Full(Option<Bytes>),
    Stream(Box<dyn Chunks>),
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
        }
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
        match &mut self.inner {
            Inner::Full(chunk) => Poll::Ready(chunk.take().map(|c| Ok(Frame::data(c)))),
            Inner::Stream(chunks) => {
                let next = std::task::ready!(chunks.poll_chunk(cx));
                if next.is_none() {
                    // Drop the render as soon as it's done.
                    self.inner = Inner::Full(None);
                }
                Poll::Ready(next.map(|c| Ok(Frame::data(c))))
            }
        }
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
