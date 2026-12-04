//! The fixture's own error type, which global_error.rs can't render, and a
//! future that makes global_error.rs wait.

use std::future::Future;
use std::task::Poll;

/// An error global_error.rs gives up on: it fails itself instead.
#[derive(Debug)]
pub struct Unrenderable;

impl std::fmt::Display for Unrenderable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the report generator is offline")
    }
}

impl std::error::Error for Unrenderable {}

/// Waits for one poll: pending once, then ready.
pub fn yield_now() -> impl Future<Output = ()> + Send {
    let mut yielded = false;
    std::future::poll_fn(move |cx| {
        if yielded {
            Poll::Ready(())
        } else {
            yielded = true;
            cx.waker().wake_by_ref();
            Poll::Pending
        }
    })
}
