//! `next::cookies()`, `next::headers()` and `next::connection()`: the
//! request's cookies and headers, read in a page, a layout, a nested async
//! component and a `metadata` export.

use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use next::NoRequestContext;
use next_test::request;

#[next_test::test]
async fn a_page_layout_component_and_metadata_read_a_cookie_and_a_header() {
    let app = next_test::app!();
    let req = request::get("/reads")
        .cookie("theme", "dark")
        .header("accept-language", "fr")
        .build();

    let res = app.request(req).await;

    assert_eq!(res.status(), 200);
    let doc = res.html();
    for part in ["layout", "page", "component"] {
        assert_eq!(doc.select(&format!("#{part}-theme")).text(), "dark");
        assert_eq!(doc.select(&format!("#{part}-language")).text(), "fr");
    }
    assert_eq!(
        doc.select("meta[name=description]").attr("content"),
        Some("dark fr")
    );
}

#[next_test::test]
async fn without_the_cookie_or_header_the_reads_find_none() {
    let doc = next_test::app!().get("/reads").await.html();

    assert_eq!(doc.select("#page-theme").text(), "none");
    assert_eq!(doc.select("#page-language").text(), "none");
    // `connection()` resolved, so the component rendered.
    assert_eq!(doc.select("#component-theme").text(), "none");
}

#[next_test::test]
async fn cookie_values_are_percent_decoded() {
    let req = request::get("/cookies")
        .cookie("theme", "dark mode; really")
        .build();

    let doc = next_test::app!().request(req).await.html();

    assert_eq!(doc.select("#first").text(), "dark mode; really");
}

#[next_test::test]
async fn several_cookie_headers_and_repeated_names_are_all_read() {
    let req = request::get("/cookies")
        .header("cookie", "theme=dark; lang=fr")
        .header("cookie", "theme=light")
        .cookie("session", "abc")
        .build();

    let doc = next_test::app!().request(req).await.html();

    // `get` gives the first, `get_all` every one, in the order they came.
    assert_eq!(doc.select("#first").text(), "dark");
    assert_eq!(doc.select("#all").text(), "dark,light");
    assert_eq!(doc.select("#session").text(), "yes");
    assert_eq!(
        doc.select("#every").text(),
        "theme=dark lang=fr theme=light session=abc"
    );
}

#[next_test::test]
async fn a_pair_that_isnt_a_cookie_is_skipped() {
    let req = request::get("/cookies")
        .header("cookie", "junk; theme=dark;; =nameless")
        .build();

    let doc = next_test::app!().request(req).await.html();

    assert_eq!(doc.select("#every").text(), "theme=dark");
}

#[next_test::test]
async fn with_a_platform_but_no_request_each_read_returns_no_request_context() {
    assert_eq!(next::cookies().await.err(), Some(NoRequestContext));
    assert_eq!(next::headers().await.err(), Some(NoRequestContext));
    assert_eq!(next::connection().await, Err(NoRequestContext));
}

#[test]
fn outside_a_request_each_read_returns_no_request_context() {
    fn poll_once<F: Future>(fut: F) -> Poll<F::Output> {
        pin!(fut)
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
    }

    assert!(matches!(
        poll_once(next::cookies()),
        Poll::Ready(Err(NoRequestContext))
    ));
    assert!(matches!(
        poll_once(next::headers()),
        Poll::Ready(Err(NoRequestContext))
    ));
    assert_eq!(
        poll_once(next::connection()),
        Poll::Ready(Err(NoRequestContext))
    );
}
