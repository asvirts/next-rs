//! Saves the final document `TestApp` sees for `/` to the file named by
//! `NEXT_RS_DOC_OUT`, for the CLI tests to compare a browser's DOM against.
//! Without it set, this does nothing.

use std::future::Future as _;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

#[test]
fn dump_home() {
    let Ok(out) = std::env::var("NEXT_RS_DOC_OUT") else {
        return;
    };
    let app = next_test::app!();
    let mut fut = Box::pin(app.get("/"));
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_pending());
    app.clock().advance(Duration::from_millis(50));
    let Poll::Ready(res) = fut.as_mut().poll(&mut cx) else {
        panic!("/ was still waiting after every boundary finished");
    };
    std::fs::write(out, res.text()).unwrap();
}
