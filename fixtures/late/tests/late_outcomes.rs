//! Late outcomes: NotFound, Forbidden, a Redirect or a failure that Suspense
//! content returns once the Shell has been sent. The status is committed by
//! then, so each is sent as a chunk the browser applies: the nearest
//! matching boundary's Route file in place of its region, the app's
//! global_error.rs or a built-in page in place of the body's contents, or a
//! redirect that works with or without JS.
//!
//! The root layout holds every Shell for 10ms and the outcomes come at 50ms.
//! Moving the Clock 1ms at a time commits the Shell first, so the outcome is
//! late; moving it in one step lands it before the commit, where it sets the
//! status as usual.

mod common;

use std::time::Duration;

use common::Frames;
use next_test::{Document, TestApp, TestResponse};

const NOINDEX: &str = "meta[name=robots][content=noindex]";

/// `path` with the Clock moving 1ms at a time: the Shell is sent before the
/// outcome happens.
fn late(path: &str) -> TestResponse {
    common::get_stepping(&next_test::app!(), path, Duration::from_millis(1))
}

/// `path` with the Clock moving in one step: everything lands before the
/// commit.
fn at_once(path: &str) -> TestResponse {
    common::get_stepping(&next_test::app!(), path, Duration::from_secs(10))
}

fn advance(app: &TestApp, ms: u64) {
    app.clock().advance(Duration::from_millis(ms));
}

/// Asserts the framework's chunks and swap scripts are all applied and gone.
fn assert_no_leftovers(doc: &Document, res: &TestResponse) {
    assert!(doc.select("template").is_empty(), "{}", res.text());
    assert!(doc.select("p.loading").is_empty(), "{}", res.text());
}

#[test]
fn a_late_not_found_renders_the_nearest_not_found_rs_in_place_of_its_region_with_noindex() {
    let res = late("/posts/draft");
    assert_eq!(res.status(), 200);

    let shell = res.shell().html();
    assert_eq!(shell.select("p.loading").text(), "Loading post…");
    assert!(shell.select(NOINDEX).is_empty(), "{shell}");

    let doc = res.html();
    assert_eq!(doc.select("body > header").text(), "root layoutready");
    assert_eq!(doc.select("section.posts > nav").text(), "posts layout");
    assert_eq!(
        doc.select("section.posts > div.posts-not-found").text(),
        "No such post."
    );
    assert_eq!(doc.select("body > footer").text(), "end");
    assert_eq!(doc.select(&format!("head > {NOINDEX}")).len(), 1, "{doc}");
    assert!(doc.select("h1").is_empty(), "{doc}");
    assert!(doc.select("script").is_empty(), "{doc}");
    assert_no_leftovers(&doc, &res);
}

#[test]
fn a_late_failure_replaces_the_region_of_the_error_rs_above_its_suspense_boundary() {
    let res = late("/widgets");
    assert_eq!(res.status(), 200);

    let doc = res.html();
    assert_eq!(doc.select("body > header").text(), "root layoutready");
    assert_eq!(doc.select("section.widgets > nav").text(), "widgets layout");
    assert_eq!(
        doc.select("section.widgets > div.widgets-error").text(),
        "Widgets failed: the gauge is offline"
    );
    assert_eq!(doc.select("body > footer").text(), "end");
    assert!(doc.select("main").is_empty(), "{doc}");
    assert!(doc.select("p.done").is_empty(), "{doc}");
    assert!(doc.select(NOINDEX).is_empty(), "{doc}");
    assert_no_leftovers(&doc, &res);
}

#[test]
fn boundaries_inside_a_region_a_late_outcome_replaced_are_dropped() {
    // `/widgets`: the gauge fails at 50ms; a boundary inside its content and
    // another beside it would finish at 80ms.
    let app = next_test::app!();
    let mut res = Frames::get_after(&app, "/widgets", 10);
    assert_eq!(res.res.status(), 200);
    let shell = Document::parse(&res.expect_frame());
    assert_eq!(shell.select("p.loading").len(), 2, "{shell}");

    advance(&app, 40);
    let caught = Document::parse(&res.expect_frame());
    assert_eq!(caught.select("div.widgets-error").len(), 1, "{caught}");

    // Nothing more comes for the dropped boundaries: only the end of the
    // document.
    advance(&app, 30);
    assert_eq!(res.expect_frame(), "</body></html>");
    res.expect_end();
}

#[test]
fn a_late_failure_finds_a_region_that_arrived_in_an_earlier_chunk() {
    // `/scores/live`: the page streams in place of the scores Segment's
    // loading state at 20ms, with the live Segment's Error boundary around
    // a gauge that fails at 50ms.
    let res = late("/scores/live");
    assert_eq!(res.status(), 200);

    let doc = res.html();
    assert_eq!(
        doc.select("body > div.live-error").text(),
        "Live scores failed: the gauge is offline"
    );
    assert!(doc.select("h1").is_empty(), "{doc}");
    assert_no_leftovers(&doc, &res);
}

#[test]
fn a_late_failure_no_error_rs_catches_renders_global_error_rs_in_place_of_the_bodys_contents() {
    let res = late("/crash");
    assert_eq!(res.status(), 200);

    let doc = res.html();
    assert_eq!(
        doc.select("body > div.global-error > h1").text(),
        "Something went wrong"
    );
    assert_eq!(
        doc.select("body > div.global-error > p#error").text(),
        "the gauge is offline"
    );
    // The head stays: the root layout's title, not global_error.rs's.
    assert_eq!(doc.select("head > title").text(), "Late outcomes");
    assert!(doc.select("header").is_empty(), "{doc}");
    assert!(doc.select("footer").is_empty(), "{doc}");
    assert!(doc.select(NOINDEX).is_empty(), "{doc}");
    assert_no_leftovers(&doc, &res);
}

#[test]
fn a_late_forbidden_no_forbidden_rs_catches_renders_the_built_in_403_in_place_of_the_body() {
    let res = late("/vault");
    assert_eq!(res.status(), 200);

    let doc = res.html();
    assert_eq!(doc.select("body > h1").text(), "403");
    assert_eq!(
        doc.select("body > p").text(),
        "This page could not be accessed."
    );
    assert_eq!(doc.select("head > title").text(), "Late outcomes");
    assert_eq!(doc.select(&format!("head > {NOINDEX}")).len(), 1, "{doc}");
    assert!(doc.select("header").is_empty(), "{doc}");
    assert_no_leftovers(&doc, &res);
}

#[test]
fn a_late_redirect_sends_a_meta_refresh_and_a_script_to_the_targets_encoded_path() {
    let res = late("/away");
    assert_eq!(res.status(), 200);

    let doc = res.html();
    assert_eq!(
        doc.select("meta[http-equiv=refresh]").attr("content"),
        Some("0;url=/hello/zo%C3%AB%20&%20co")
    );
    assert!(
        doc.select("script")
            .text()
            .contains("location.replace(\"/hello/zo%C3%AB%20&%20co\")"),
        "{}",
        res.text()
    );

    // The target is the page the browser ends up on.
    let target = late("/hello/zo%C3%AB%20&%20co");
    assert_eq!(target.html().select("h1").text(), "Hello, zoë & co");
}

#[test]
fn the_same_pages_answer_404_500_403_and_307_when_their_outcome_lands_before_the_commit() {
    let res = at_once("/posts/draft");
    assert_eq!(res.status(), 404);
    let doc = res.html();
    assert_eq!(doc.select("div.posts-not-found").text(), "No such post.");
    assert_eq!(doc.select(&format!("head > {NOINDEX}")).len(), 1, "{doc}");

    let res = at_once("/widgets");
    assert_eq!(res.status(), 500);
    assert_eq!(
        res.html()
            .select("section.widgets > div.widgets-error")
            .text(),
        "Widgets failed: the gauge is offline"
    );

    let res = at_once("/crash");
    assert_eq!(res.status(), 500);
    assert_eq!(
        res.html().select("head > title").text(),
        "Something went wrong"
    );

    assert_eq!(at_once("/vault").status(), 403);

    let res = at_once("/away");
    assert_eq!(res.status(), 307);
    assert_eq!(res.headers()["location"], "/hello/zo%C3%AB%20&%20co");
}
