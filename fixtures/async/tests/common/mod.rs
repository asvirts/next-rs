//! Drives a request by hand on a bare executor, with no async runtime: a
//! request that tried to spawn, or needed a runtime's timers, couldn't finish.

#![allow(dead_code)]

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, Wake, Waker};

use next_test::{TestApp, TestResponse};

/// 2026-01-01T00:00:00Z, where the Test Clock starts, in milliseconds.
pub const START_MS: u128 = 1_767_225_600_000;

/// A waker that records whether it was woken.
#[derive(Default)]
struct Flag(AtomicBool);

impl Wake for Flag {
    fn wake(self: Arc<Self>) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// A request in flight, polled by hand.
pub struct InFlight {
    fut: Pin<Box<dyn Future<Output = TestResponse> + Send>>,
    flag: Arc<Flag>,
}

impl InFlight {
    /// Sends a GET and polls it until it waits on something.
    pub fn get(app: &TestApp, path: &'static str) -> Self {
        let app = app.clone();
        let mut req = Self {
            fut: Box::pin(async move { app.get(path).await }),
            flag: Arc::new(Flag::default()),
        };
        assert!(req.run().is_none(), "{path} finished without waiting");
        req
    }

    /// Polls until the response is ready, or until a poll leaves the request
    /// waiting with nothing left to wake it.
    pub fn run(&mut self) -> Option<TestResponse> {
        let waker = Waker::from(self.flag.clone());
        let mut cx = Context::from_waker(&waker);
        loop {
            self.flag.0.store(false, Ordering::SeqCst);
            if let Poll::Ready(res) = self.fut.as_mut().poll(&mut cx) {
                return Some(res);
            }
            if !self.flag.0.load(Ordering::SeqCst) {
                return None;
            }
        }
    }
}
