//! A page with Suspense boundaries streams: the Shell goes as soon as
//! everything outside them is ready, and each boundary's content follows in
//! the order they finish.
//!
//! These tests read the body frame by frame on a bare executor, moving the
//! Test Clock by hand between frames.

mod common;

use std::future::Future as _;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use common::Frames;
use http::Request;
use next_test::{TestApp, TestResponse};

fn advance(app: &TestApp, ms: u64) {
    app.clock().advance(Duration::from_millis(ms));
}

#[test]
fn the_shell_carries_the_fallbacks_and_the_status_before_any_boundary_finishes() {
    let app = next_test::app!();
    let mut res = Frames::get(&app, "/");
    assert_eq!(res.res.status(), 200);
    assert_eq!(
        res.res.headers().get("x-accel-buffering").unwrap(),
        "no",
        "a streamed document asks proxies not to buffer it"
    );

    let shell = res.expect_frame();
    let doc = next_test::Document::parse(&shell);
    assert_eq!(doc.select("h1").text(), "Home");
    assert_eq!(
        doc.select("section.first p.loading").text(),
        "Loading first…"
    );
    assert_eq!(
        doc.select("section.second p.loading").text(),
        "Loading second…"
    );
    assert!(doc.select("p.done").is_empty(), "{shell}");
    // The Shell stops at the root layout's `</body>`, which comes last.
    assert!(shell.contains("<footer>end</footer>"), "{shell}");
    assert!(!shell.contains("</body>"), "{shell}");
    assert!(
        res.next().is_none(),
        "a frame came before any boundary finished"
    );
}

#[test]
fn boundaries_stream_in_the_order_they_finish_then_the_document_closes() {
    let app = next_test::app!();
    let mut res = Frames::get(&app, "/");
    res.expect_frame();

    // The second boundary finishes first, at 20ms.
    advance(&app, 20);
    let second = res.expect_frame();
    assert!(second.contains("<p class=\"done\">second</p>"), "{second}");
    assert!(!second.contains("first"), "{second}");
    assert!(res.next().is_none(), "the first boundary hasn't finished");

    advance(&app, 30);
    let first = res.expect_frame();
    assert!(first.contains("<p class=\"done\">first</p>"), "{first}");

    let tail = res.expect_frame();
    assert_eq!(tail, "</body></html>");
    res.expect_end();
}

/// GETs `path` through `TestApp::get`, advancing the Clock by `ms` once the
/// request is waiting on it.
fn get_after(app: &TestApp, path: &'static str, ms: u64) -> TestResponse {
    let mut fut = Box::pin(app.get(path));
    let mut cx = Context::from_waker(Waker::noop());
    assert!(
        fut.as_mut().poll(&mut cx).is_pending(),
        "{path} didn't wait"
    );
    advance(app, ms);
    let Poll::Ready(res) = fut.as_mut().poll(&mut cx) else {
        panic!("{path} was still waiting after advancing {ms}ms");
    };
    res
}

#[test]
fn text_and_html_are_the_final_document_and_shell_is_what_came_first() {
    let app = next_test::app!();
    let res = get_after(&app, "/", 50);

    let shell = res.shell().html();
    assert_eq!(shell.select("p.loading").len(), 2);
    assert!(shell.select("p.done").is_empty());

    let doc = res.html();
    assert_eq!(doc.select("section.first p.done").text(), "first");
    assert_eq!(doc.select("section.second p.done").text(), "second");
    assert!(doc.select("p.loading").is_empty(), "{}", res.text());
    assert!(doc.select("template").is_empty(), "{}", res.text());
    assert!(doc.select("script").is_empty(), "{}", res.text());
    assert!(res.text().ends_with("<footer>end</footer></body></html>"));
}

#[test]
fn a_boundary_that_finished_before_the_shell_was_ready_is_sent_in_place() {
    // `/held`: a component outside any boundary holds the Shell for 60ms;
    // the boundary finishes at 20ms.
    let app = next_test::app!();
    let res = get_after(&app, "/held", 60);

    assert_eq!(res.status(), 200);
    assert_eq!(res.shell().text(), res.text(), "it came as one frame");
    assert!(res.headers().get("x-accel-buffering").is_none());
    let doc = res.html();
    assert_eq!(doc.select("main p.done").len(), 2);
    assert!(doc.select("p.loading").is_empty(), "{}", res.text());
    assert!(!res.text().contains("<template"), "{}", res.text());
    assert!(!res.text().contains("<script"), "{}", res.text());
}

#[test]
fn a_boundary_reads_the_environment_after_the_shell_is_sent() {
    let app = next_test::app!();
    let mut res = Frames::get(&app, "/env");
    let shell = res.expect_frame();
    assert!(shell.contains("Loading greeting…"), "{shell}");

    advance(&app, 20);
    let chunk = res.expect_frame();
    assert!(
        chunk.contains("<p class=\"greeting\">from .env.test</p>"),
        "{chunk}"
    );
}

#[test]
fn head_answers_once_the_shell_is_ready_without_waiting_for_boundaries() {
    let app = next_test::app!();
    let mut res = Frames::open(&app, Request::head("/").body(()).unwrap());
    assert_eq!(res.res.status(), 200);
    res.expect_end();
}

#[test]
fn a_page_with_no_suspense_is_one_frame() {
    let app = next_test::app!();
    let mut res = Frames::get(&app, "/plain");
    let doc = res.expect_frame();
    assert!(doc.starts_with("<!DOCTYPE html>"), "{doc}");
    assert!(doc.ends_with("</html>"), "{doc}");
    res.expect_end();
    assert!(res.res.headers().get("x-accel-buffering").is_none());
}

#[test]
fn a_streaming_body_is_send() {
    fn assert_send<T: Send>(_: &T) {}
    let app = next_test::app!();
    let res = Frames::get(&app, "/");
    assert_send(&res.res);
}

/// The path of every page in the fixture's `app/` folder.
fn every_page() -> Vec<String> {
    fn walk(dir: &std::path::Path, path: &str, pages: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let name = entry.file_name().into_string().unwrap();
            if entry.file_type().unwrap().is_dir() {
                walk(&entry.path(), &format!("{path}/{name}"), pages);
            } else if name == "page.rs" {
                pages.push(if path.is_empty() {
                    "/".into()
                } else {
                    path.into()
                });
            }
        }
    }
    let mut pages = Vec::new();
    walk(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("app"),
        "",
        &mut pages,
    );
    pages.sort();
    pages
}

/// Moving the Clock in one big step finishes every boundary at once, so each
/// is sent in place: in the Shell if the Shell was still waiting, and
/// otherwise in the chunk of the boundary around it. Moving it 1ms at a time
/// streams each one on its own. Either way the document ends up the same.
#[test]
fn every_page_ends_up_the_same_whether_the_clock_moves_in_one_step_or_many() {
    let pages = every_page();
    assert!(pages.len() >= 8, "{pages:?}");
    for path in &pages {
        let at_once = common::get_stepping(&next_test::app!(), path, Duration::from_secs(10));
        let by_ms = common::get_stepping(&next_test::app!(), path, Duration::from_millis(1));
        assert_eq!(at_once.status(), by_ms.status(), "{path}");
        assert_eq!(at_once.text(), by_ms.text(), "{path}");
        assert!(
            at_once.html().select("p.loading").is_empty(),
            "{path}: {}",
            at_once.text()
        );
    }
}
