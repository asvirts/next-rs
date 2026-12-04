//! Drives a request and its body by hand on a bare executor, with no async
//! runtime: a render that tried to spawn, or needed a runtime's timers,
//! couldn't finish.

#![allow(dead_code)]

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, Wake, Waker};
use std::time::Duration;

use bytes::Bytes;
use http::Request;
use next_test::{StreamingResponse, TestApp, TestResponse};

/// A waker that records whether it was woken.
#[derive(Default)]
struct Flag(AtomicBool);

impl Wake for Flag {
    fn wake(self: Arc<Self>) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// Polls `poll` until it's ready, or until it leaves the work waiting with
/// nothing left to wake it.
fn drive<T>(flag: &Arc<Flag>, mut poll: impl FnMut(&mut Context<'_>) -> Poll<T>) -> Option<T> {
    let waker = Waker::from(flag.clone());
    let mut cx = Context::from_waker(&waker);
    loop {
        flag.0.store(false, Ordering::SeqCst);
        if let Poll::Ready(out) = poll(&mut cx) {
            return Some(out);
        }
        if !flag.0.load(Ordering::SeqCst) {
            return None;
        }
    }
}

/// A response being read frame by frame.
pub struct Frames {
    pub res: StreamingResponse,
    flag: Arc<Flag>,
}

impl Frames {
    /// Sends `req` and polls until its head has arrived, which must not
    /// wait on the Clock.
    pub fn open(app: &TestApp, req: Request<()>) -> Self {
        let app = app.clone();
        let flag = Arc::new(Flag::default());
        let mut fut: Pin<Box<dyn Future<Output = StreamingResponse> + Send>> =
            Box::pin(async move { app.open(req).await });
        let res = drive(&flag, |cx| fut.as_mut().poll(cx))
            .expect("the response's head waited on the Clock");
        Self { res, flag }
    }

    /// Sends a GET for `path`; see [`Frames::open`].
    pub fn get(app: &TestApp, path: &str) -> Self {
        Self::open(app, Request::get(path).body(()).unwrap())
    }

    /// Sends a GET for `path`, moving the Clock on by `ms` once the request
    /// is left waiting for its head, which must then be ready.
    pub fn get_after(app: &TestApp, path: &str, ms: u64) -> Self {
        let req = Request::get(path).body(()).unwrap();
        let app = app.clone();
        let flag = Arc::new(Flag::default());
        let mut fut: Pin<Box<dyn Future<Output = StreamingResponse> + Send>> = Box::pin({
            let app = app.clone();
            async move { app.open(req).await }
        });
        assert!(
            drive(&flag, |cx| fut.as_mut().poll(cx)).is_none(),
            "{path}'s head didn't wait on the Clock"
        );
        app.clock().advance(Duration::from_millis(ms));
        let res = drive(&flag, |cx| fut.as_mut().poll(cx))
            .unwrap_or_else(|| panic!("{path}'s head was still waiting after {ms}ms"));
        Self { res, flag }
    }

    /// The next frame, if one is ready without the Clock moving:
    /// `Some(None)` once the body has ended.
    pub fn next(&mut self) -> Option<Option<Bytes>> {
        let res = &mut self.res;
        drive(&self.flag, |cx| res.poll_frame(cx))
    }

    /// The next frame as text, which must be ready.
    pub fn expect_frame(&mut self) -> String {
        let frame = self
            .next()
            .expect("no frame was ready")
            .expect("the body ended");
        String::from_utf8(frame.to_vec()).expect("a UTF-8 frame")
    }

    /// Asserts that the body has ended.
    pub fn expect_end(&mut self) {
        assert_eq!(self.next(), Some(None), "the body didn't end");
    }
}

/// GETs `path` through `TestApp::get`, moving the Clock on by `step` each
/// time the request is left waiting, until the whole response has arrived.
pub fn get_stepping(app: &TestApp, path: &str, step: Duration) -> TestResponse {
    let flag = Arc::new(Flag::default());
    let mut fut = Box::pin(app.get(path));
    for _ in 0..100_000 {
        if let Some(res) = drive(&flag, |cx| fut.as_mut().poll(cx)) {
            return res;
        }
        app.clock().advance(step);
    }
    panic!("{path} was still waiting after 100000 steps of {step:?}");
}
