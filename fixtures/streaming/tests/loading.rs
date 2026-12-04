//! A Segment's `loading.rs` shows while that Segment's page, and everything
//! below it, loads. As in Next, it renders inside the Segment's layout, so
//! the layouts above and in the Segment are part of the Shell.
//!
//! `/dashboard` has a layout and a loading state; its page and the pages of
//! `reports` and `settings` below it each take 30ms. `settings` has a layout
//! and a loading state of its own. `fast`'s page never waits.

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
fn the_shell_has_the_layouts_around_the_loading_state_and_the_page_streams_in_later() {
    let app = next_test::app!();
    let mut res = Frames::get(&app, "/dashboard");
    assert_eq!(res.res.status(), 200);

    let shell = Document::parse(&res.expect_frame());
    assert_eq!(shell.select("header").text(), "root layout");
    assert_eq!(shell.select("nav").text(), "dashboard layout");
    assert_eq!(
        shell.select("section.dashboard > p.loading").text(),
        "Loading dashboard…"
    );
    assert_eq!(shell.select("footer").text(), "end");
    assert!(shell.select("h1").is_empty(), "{shell}");
    assert!(res.next().is_none(), "the page was sent before it finished");

    advance(&app, 30);
    let page = Document::parse(&res.expect_frame());
    assert_eq!(page.select("p.done").text(), "dashboard");
    assert_eq!(res.expect_frame(), "</body></html>");
    res.expect_end();

    let doc = final_document("/dashboard");
    assert_eq!(
        doc.select("section.dashboard > main > h1").text(),
        "Dashboard"
    );
    assert!(doc.select("p.loading").is_empty(), "{doc}");
}

#[test]
fn a_slow_page_in_a_child_segment_shows_the_parents_loading_state_inside_the_parents_layout() {
    let app = next_test::app!();
    let mut res = Frames::get(&app, "/dashboard/reports");
    let shell = Document::parse(&res.expect_frame());
    assert_eq!(shell.select("nav").text(), "dashboard layout");
    assert_eq!(
        shell.select("section.dashboard > p.loading").text(),
        "Loading dashboard…"
    );
    assert!(shell.select("h1").is_empty(), "{shell}");

    advance(&app, 30);
    let page = Document::parse(&res.expect_frame());
    assert_eq!(page.select("p.done").text(), "reports");

    let doc = final_document("/dashboard/reports");
    assert_eq!(
        doc.select("section.dashboard > main > h1").text(),
        "Reports"
    );
    assert!(doc.select("p.loading").is_empty(), "{doc}");
}

#[test]
fn a_child_segment_with_its_own_loading_state_uses_its_own_inside_its_own_layout() {
    let app = next_test::app!();
    let mut res = Frames::get(&app, "/dashboard/settings");
    let shell = Document::parse(&res.expect_frame());
    // The dashboard's loading state holds the settings layout, which is
    // ready, so it's sent in place, with the settings loading state in it.
    assert_eq!(shell.select("nav").text(), "dashboard layout");
    assert_eq!(
        shell
            .select("section.dashboard > section.settings > h2")
            .text(),
        "settings layout"
    );
    assert_eq!(
        shell.select("section.settings > p.loading").text(),
        "Loading settings…"
    );
    assert_eq!(shell.select("p.loading").len(), 1, "{shell}");
    assert!(res.next().is_none(), "the page was sent before it finished");

    advance(&app, 30);
    let page = Document::parse(&res.expect_frame());
    assert_eq!(page.select("p.done").text(), "settings");

    let doc = final_document("/dashboard/settings");
    assert_eq!(
        doc.select("section.settings > main > h1").text(),
        "Settings"
    );
    assert!(doc.select("p.loading").is_empty(), "{doc}");
}

#[test]
fn a_fast_page_under_a_loading_state_is_sent_in_place_with_no_loading_state() {
    let app = next_test::app!();
    let mut res = Frames::get(&app, "/dashboard/fast");
    assert!(res.res.headers().get("x-accel-buffering").is_none());
    let markup = res.expect_frame();
    res.expect_end();

    let doc = Document::parse(&markup);
    assert_eq!(doc.select("section.dashboard > main > h1").text(), "Fast");
    assert!(doc.select("p.loading").is_empty(), "{markup}");
    assert!(!markup.contains("<template"), "{markup}");
    assert!(!markup.contains("<script"), "{markup}");
}
