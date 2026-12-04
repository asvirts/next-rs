//! Drives a request by hand on a bare executor, with no async runtime, so a
//! test can move the Test Clock between polls.

#![allow(dead_code)]

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, Wake, Waker};

use next_test::{StreamingResponse, TestApp, TestResponse};

/// A waker that records whether it was woken.
#[derive(Default)]
struct Flag(AtomicBool);

impl Wake for Flag {
    fn wake(self: Arc<Self>) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// Polls `fut` until it's ready, or until it leaves the work waiting with
/// nothing left to wake it.
fn drive<T>(flag: &Arc<Flag>, fut: &mut Pin<Box<dyn Future<Output = T> + Send>>) -> Option<T> {
    let waker = Waker::from(flag.clone());
    let mut cx = Context::from_waker(&waker);
    loop {
        flag.0.store(false, Ordering::SeqCst);
        if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
            return Some(out);
        }
        if !flag.0.load(Ordering::SeqCst) {
            return None;
        }
    }
}

/// A future in flight, polled by hand.
pub struct InFlight<T> {
    fut: Pin<Box<dyn Future<Output = T> + Send>>,
    flag: Arc<Flag>,
}

impl<T> InFlight<T> {
    /// Polls until the future is ready, or until a poll leaves it waiting
    /// with nothing left to wake it.
    pub fn run(&mut self) -> Option<T> {
        drive(&self.flag, &mut self.fut)
    }
}

impl InFlight<TestResponse> {
    /// Sends a GET for `path`, and polls it until it waits on something.
    pub fn get(app: &TestApp, path: &'static str) -> Self {
        let app = app.clone();
        let mut req = Self {
            fut: Box::pin(async move { app.get(path).await }),
            flag: Arc::new(Flag::default()),
        };
        assert!(req.run().is_none(), "{path} finished without waiting");
        req
    }
}

impl InFlight<StreamingResponse> {
    /// Sends a GET for `path` and polls it until it waits on something: the
    /// response's head, with its Shell, is ready once it runs to completion.
    pub fn open(app: &TestApp, path: &'static str) -> Self {
        let app = app.clone();
        let mut req = Self {
            fut: Box::pin(
                async move { app.open(http::Request::get(path).body(()).unwrap()).await },
            ),
            flag: Arc::new(Flag::default()),
        };
        assert!(req.run().is_none(), "{path}'s head came without waiting");
        req
    }
}

/// The next frame of `res` as text, which must be ready without the Clock
/// moving.
pub fn frame(res: &mut StreamingResponse) -> String {
    let flag = Arc::new(Flag::default());
    let waker = Waker::from(flag);
    let mut cx = Context::from_waker(&waker);
    match res.poll_frame(&mut cx) {
        Poll::Ready(Some(bytes)) => String::from_utf8(bytes.to_vec()).expect("a UTF-8 frame"),
        Poll::Ready(None) => panic!("the body ended"),
        Poll::Pending => panic!("no frame was ready"),
    }
}
