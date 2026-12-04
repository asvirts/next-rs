//! `next_test::render` renders async components and Suspense boundaries on
//! their own, on a fresh Test Platform, and gives back the document with
//! every boundary's content in place.

use fixture_streaming::components::{Delayed, Greeting, Loading};
use next::{Suspense, rsx};

#[next_test::test]
async fn an_async_component_reads_the_test_platforms_environment() {
    let doc = next_test::render(rsx! { Greeting { ms: 0 } }).await;

    assert_eq!(doc.select("p.greeting").text(), "from .env.test");
}

#[next_test::test]
async fn a_suspense_boundary_renders_with_its_content_in_place() {
    let doc = next_test::render(rsx! {
        main {
            Suspense { fallback: rsx! { Loading { label: "greeting" } },
                Greeting { ms: 20 }
            }
        }
    })
    .await;

    assert_eq!(doc.select("main > p.greeting").text(), "from .env.test");
    assert!(doc.select("p.loading").is_empty(), "{doc}");
}

#[next_test::test]
async fn nested_boundaries_and_sleeps_all_finish() {
    let doc = next_test::render(rsx! {
        section {
            Suspense { fallback: rsx! { Loading { label: "outer" } },
                Delayed { ms: 50, label: "outer" }
                Suspense { fallback: rsx! { Loading { label: "inner" } },
                    Delayed { ms: 500, label: "inner" }
                }
            }
            Delayed { ms: 10, label: "outside" }
        }
    })
    .await;

    assert_eq!(
        doc.select("section > p.done").text(),
        "outerinneroutside",
        "{doc}"
    );
    assert!(doc.select("p.loading, template").is_empty(), "{doc}");
}

#[test]
fn renders_with_no_runtime_and_no_test_attribute() {
    let doc = block_on(next_test::render(rsx! {
        Suspense { Delayed { ms: 5, label: "done" } }
    }));

    assert_eq!(doc.select("p.done").text(), "done");
}

/// Polls `fut` to completion on the current thread, with no async runtime.
fn block_on<F: std::future::Future>(fut: F) -> F::Output {
    use std::sync::Arc;
    use std::task::{Context, Poll, Wake, Waker};

    struct Unpark(std::thread::Thread);
    impl Wake for Unpark {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }

    let waker = Waker::from(Arc::new(Unpark(std::thread::current())));
    let mut cx = Context::from_waker(&waker);
    let mut fut = std::pin::pin!(fut);
    loop {
        if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
            return out;
        }
        std::thread::park();
    }
}
