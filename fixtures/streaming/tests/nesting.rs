//! Suspense boundaries nest. A boundary inside another's content is part of
//! that content: it's never sent before the boundary around it, and if it
//! has finished by the time that boundary's content is sent, it's sent in
//! place, with no fallback.
//!
//! These tests read the body frame by frame on a bare executor, moving the
//! Test Clock by hand between frames.

mod common;

use std::time::Duration;

use common::Frames;
use next_test::{Document, TestApp};

fn advance(app: &TestApp, ms: u64) {
    app.clock().advance(Duration::from_millis(ms));
}

/// The final document `TestApp::get` sees for `path`, on a fresh app whose
/// Clock moves 1ms at a time.
fn final_document(path: &str) -> Document {
    common::get_stepping(&next_test::app!(), path, Duration::from_millis(1)).html()
}

#[test]
fn an_inner_boundary_that_finishes_first_is_not_sent_before_the_outer_one() {
    // `/nested`: the inner boundary finishes at 20ms, the outer at 40ms.
    let app = next_test::app!();
    let mut res = Frames::get(&app, "/nested");
    let shell = res.expect_frame();
    assert!(shell.contains("Loading outer…"), "{shell}");
    assert!(!shell.contains("inner"), "{shell}");

    advance(&app, 20);
    assert!(
        res.next().is_none(),
        "the inner boundary was sent before the outer one"
    );

    advance(&app, 20);
    let outer = Document::parse(&res.expect_frame());
    assert_eq!(outer.select("p.done").text(), "outerinner");
    assert_eq!(res.expect_frame(), "</body></html>");
    res.expect_end();
}

#[test]
fn an_inner_boundary_ready_when_the_outer_one_is_sent_is_inlined_in_it() {
    let app = next_test::app!();
    let mut res = Frames::get(&app, "/nested");
    res.expect_frame();
    advance(&app, 40);
    let chunk = res.expect_frame();
    let outer = Document::parse(&chunk);
    assert_eq!(outer.select("section.inner p.done").text(), "inner");
    assert!(!chunk.contains("Loading inner…"), "{chunk}");

    let doc = final_document("/nested");
    assert_eq!(doc.select("main > p.done").text(), "outer");
    assert_eq!(doc.select("section.inner p.done").text(), "inner");
    assert!(doc.select("p.loading").is_empty());
}

#[test]
fn nested_boundaries_that_finish_in_turn_each_stream_after_the_one_around_them() {
    // `/staged`: outer, middle and inner finish at 20, 40 and 60ms.
    let app = next_test::app!();
    let mut res = Frames::get(&app, "/staged");
    let shell = Document::parse(&res.expect_frame());
    assert_eq!(shell.select("p.loading").text(), "Loading outer…");

    advance(&app, 20);
    let outer = Document::parse(&res.expect_frame());
    assert_eq!(outer.select("p.done").text(), "outer");
    assert_eq!(outer.select("p.loading").text(), "Loading middle…");
    assert!(res.next().is_none());

    advance(&app, 20);
    let middle = Document::parse(&res.expect_frame());
    assert_eq!(middle.select("p.done").text(), "middle");
    assert_eq!(middle.select("p.loading").text(), "Loading inner…");
    assert!(res.next().is_none());

    advance(&app, 20);
    let inner = Document::parse(&res.expect_frame());
    assert_eq!(inner.select("p.done").text(), "inner");
    assert!(inner.select("p.loading").is_empty());
    assert_eq!(res.expect_frame(), "</body></html>");
    res.expect_end();

    let doc = final_document("/staged");
    assert_eq!(doc.select("main > p.done").text(), "outer");
    assert_eq!(doc.select("section.middle > p.done").text(), "middle");
    assert_eq!(doc.select("section.inner > p.done").text(), "inner");
    assert!(doc.select("p.loading").is_empty());
    assert!(doc.select("template").is_empty());
}
