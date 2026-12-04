//! A body streamed in chunks, one of which reads the request's headers as
//! it's polled.

use std::pin::Pin;
use std::task::{Context, Poll};

use next::Body;
use next::http::Response;

pub fn get() -> Response<Body> {
    Response::new(Body::from_stream(Chunks { next: 0 }))
}

/// `one`, then the request's `x-name` header, then `three`, each its own
/// chunk.
struct Chunks {
    next: usize,
}

impl futures_core::Stream for Chunks {
    type Item = String;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<String>> {
        self.next += 1;
        Poll::Ready(match self.next {
            1 => Some("one\n".to_owned()),
            2 => {
                let headers = std::pin::pin!(next::headers());
                let Poll::Ready(headers) = headers.poll(cx) else {
                    unreachable!("the headers are read at once")
                };
                let name = headers
                    .map(|h| h.get("x-name").map(|v| v.to_str().unwrap().to_owned()))
                    .unwrap_or_else(|_| Some("no request context".to_owned()));
                Some(format!("{}\n", name.unwrap_or_default()))
            }
            3 => Some("three\n".to_owned()),
            _ => None,
        })
    }
}
