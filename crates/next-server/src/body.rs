//! The response body.

use std::convert::Infallible;
use std::pin::Pin;
use std::task::{Context, Poll};

use bytes::Bytes;
use http_body::{Frame, SizeHint};

/// The body of every response the server core produces.
///
/// It's a stream of chunks. In this milestone every page is one chunk; once
/// pages stream, a body sends the Shell and then each Suspense boundary
/// without the Service's types changing.
#[derive(Debug, Default)]
pub struct Body {
    chunk: Option<Bytes>,
}

impl Body {
    /// A body of one chunk.
    pub fn full(chunk: impl Into<Bytes>) -> Self {
        let chunk = chunk.into();
        Self {
            chunk: (!chunk.is_empty()).then_some(chunk),
        }
    }

    /// An empty body.
    pub fn empty() -> Self {
        Self::default()
    }
}

impl http_body::Body for Body {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        Poll::Ready(self.chunk.take().map(|c| Ok(Frame::data(c))))
    }

    fn is_end_stream(&self) -> bool {
        self.chunk.is_none()
    }

    fn size_hint(&self) -> SizeHint {
        SizeHint::with_exact(self.chunk.as_ref().map_or(0, |c| c.len() as u64))
    }
}
