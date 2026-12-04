//! Drives a request and its body by hand on a bare executor, on the test's
//! own thread, moving the Clock only when the test says so.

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
    res: StreamingResponse,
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

    /// The next frame, if one is ready without the Clock moving:
    /// `Some(None)` once the body has ended.
    pub fn next(&mut self) -> Option<Option<Bytes>> {
        let res = &mut self.res;
        drive(&self.flag, |cx| res.poll_frame(cx))
    }

    /// Reads frames until the body ends, which it must without the Clock
    /// moving.
    pub fn read_to_end(&mut self) {
        while let Some(frame) = self.next() {
            if frame.is_none() {
                return;
            }
        }
        panic!("the body was left waiting");
    }
}

/// Sends `req`, moving the Clock on by `step` each time it's left waiting,
/// until the whole response has arrived.
pub fn send_stepping(app: &TestApp, req: Request<()>, step: Duration) -> TestResponse {
    let flag = Arc::new(Flag::default());
    let mut fut = Box::pin(app.request(req));
    for _ in 0..100_000 {
        if let Some(res) = drive(&flag, |cx| fut.as_mut().poll(cx)) {
            return res;
        }
        app.clock().advance(step);
    }
    panic!("the request was still waiting after 100000 steps of {step:?}");
}

/// GETs `path`, moving the Clock 1ms at a time, so Suspense content that
/// waits on it lands after the Shell was sent.
pub fn get(app: &TestApp, path: &str) -> TestResponse {
    send_stepping(
        app,
        Request::get(path).body(()).unwrap(),
        Duration::from_millis(1),
    )
}
