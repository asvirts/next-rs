//! `next_test::render`: one view, rendered on its own.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, Wake, Waker};

use next_server::Mode;
use next_view::{Chunk, Render, View, stream};

use crate::{Document, TestClock, test_platform};

/// Renders `view` on its own, inside a request scope on a fresh Test
/// Platform, and returns the document it makes: the same [`Document`]
/// [`TestResponse::html`](crate::TestResponse::html) returns.
///
/// `view` can be anything a page renders: a Server component, a Shared
/// component, an async component or a raw `rsx!` block.
///
/// ```ignore
/// let doc = next_test::render(rsx! { Card { title: "x" } }).await;
/// assert_eq!(doc.select("h2").text(), "x");
/// ```
///
/// - `next::platform()` and `next::env` read the fresh Test Platform, as
///   they would inside a request: its Env is the [`TestEnv`](crate::TestEnv)
///   of the crate under test.
/// - It waits for everything, Suspense content included, and the document
///   has each Suspense boundary's content in place of its fallback, as a
///   browser ends up with.
/// - Its Clock is a [`TestClock`] that `render` moves forward itself
///   whenever the view is waiting only on sleeps, to the end of the next
///   one, so a view that sleeps renders as though the time had passed.
/// - A view that isn't a whole document comes back as its markup alone,
///   with no `html`, `head` or `body` added around it.
///
/// Panics if the view fails, or returns NotFound, Forbidden, Unauthorized or
/// a Redirect, that no boundary inside it handles, with the error as the
/// message.
pub async fn render(view: impl View) -> Document {
    let clock = TestClock::new();
    let platform = test_platform().clock(clock.clone()).build();
    let markup = MovingClock {
        clock,
        fut: Box::pin(next_server::with_platform(
            platform,
            Mode::Test,
            markup(view),
        )),
    }
    .await;
    Document::parse_view(&markup)
}

/// The markup `view` streams, from its Shell to the content of its last
/// Suspense boundary, with every chunk applied.
async fn markup(view: impl View) -> String {
    let (mut shell, mut pending) = Render::new().finish(view).await.into_parts();
    if let Some(error) = shell.take_failure() {
        panic!("the view failed: {error:?}");
    }
    let mut sent = shell.into_string();
    while let Some(chunk) = std::future::poll_fn(|cx| pending.poll_next(cx)).await {
        match chunk {
            Chunk::Content { id, html } => {
                sent.push_str(&stream::content_chunk(id, html.as_str()));
            }
            Chunk::Caught { id, status, html } => {
                let noindex = matches!(status, 401 | 403 | 404);
                sent.push_str(&stream::region_chunk(id, noindex, html.as_str()));
            }
            Chunk::Uncaught(error) => panic!("the view failed: {error:?}"),
        }
    }
    stream::final_document(&sent)
}

/// A future that moves `clock` to the end of its next sleep whenever `fut`
/// is left waiting with nothing else to wake it during the poll.
struct MovingClock<F> {
    clock: TestClock,
    fut: Pin<Box<F>>,
}

impl<F: Future> Future for MovingClock<F> {
    type Output = F::Output;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<F::Output> {
        loop {
            let woken = Arc::new(Woken {
                woken: AtomicBool::new(false),
                waker: cx.waker().clone(),
            });
            let waker = Waker::from(woken.clone());
            if let Poll::Ready(out) = self.fut.as_mut().poll(&mut Context::from_waker(&waker)) {
                return Poll::Ready(out);
            }
            // Something is ready to make progress: let it, before time moves.
            if woken.woken.load(Ordering::SeqCst) {
                return Poll::Pending;
            }
            if !self.clock.advance_to_next_sleep() {
                // Waiting on something other than the Clock.
                return Poll::Pending;
            }
        }
    }
}

/// A waker that records that it was woken, and passes the wake on.
struct Woken {
    woken: AtomicBool,
    waker: Waker,
}

impl Wake for Woken {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.woken.store(true, Ordering::SeqCst);
        self.waker.wake_by_ref();
    }
}
