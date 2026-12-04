//! Error boundaries: a Segment's `error.rs` replaces its region when
//! anything inside it fails, and renders inside the layouts above it.

use std::time::Duration;

use http::Request;
use next_test::{Document, StreamingResponse, TestResponse};

/// Asserts that `res` is a 500 whose document is the app's own, inside the
/// root layout, rather than the built-in 500.
fn assert_app_error_page(res: &TestResponse) {
    assert_eq!(res.status(), 500, "{}", res.text());
    let doc = res.html();
    assert_eq!(doc.select("title").text(), "Boundaries fixture", "{doc}");
    assert_eq!(doc.select("body > header").text(), "root layout", "{doc}");
    assert_eq!(doc.select("body > footer").text(), "end", "{doc}");
}

#[next_test::test]
async fn a_page_that_doesnt_fail_renders_normally() {
    let res = next_test::app!().get("/").await;

    assert_eq!(res.status(), 200, "{}", res.text());
    assert_eq!(res.html().select("h1").text(), "Home");
}

#[next_test::test]
async fn a_failing_page_renders_its_segments_error_rs_inside_the_layouts_above_it() {
    let res = next_test::app!().get("/blog").await;

    assert_app_error_page(&res);
    let doc = res.html();
    assert_eq!(doc.select("section.blog > nav").text(), "blog layout");
    assert_eq!(
        doc.select("section.blog > div.blog-error > p").text(),
        "The post `draft` isn't published yet."
    );
    assert!(doc.select("h1").is_empty(), "{doc}");
    assert!(doc.select(".root-error").is_empty(), "{doc}");
}

#[next_test::test]
async fn error_rs_downcasts_to_the_apps_own_error_type_and_shows_any_other_error_itself() {
    let res = next_test::app!().get("/blog/gauge").await;

    assert_app_error_page(&res);
    let doc = res.html();
    assert_eq!(
        doc.select("section.blog > div.blog-error > p").text(),
        "The blog failed: invalid digit found in string"
    );
    assert!(doc.select("h1").is_empty(), "{doc}");
}

#[next_test::test]
async fn a_failing_layout_goes_to_the_parents_error_rs_not_its_own() {
    let res = next_test::app!().get("/shop").await;

    assert_app_error_page(&res);
    let doc = res.html();
    assert_eq!(
        doc.select("body > div.root-error > p#error").text(),
        "number too large to fit in target type"
    );
    assert!(doc.select(".shop-error").is_empty(), "{doc}");
    assert!(doc.select("section.shop").is_empty(), "{doc}");
}

#[next_test::test]
async fn the_first_failure_in_document_order_wins_within_a_region() {
    let res = next_test::app!().get("/blog/widgets").await;

    assert_app_error_page(&res);
    assert_eq!(
        res.html().select("div.blog-error > p").text(),
        "The blog failed: cannot parse integer from empty string"
    );
}

#[next_test::test]
async fn failures_under_two_error_rs_files_are_each_caught_by_their_own() {
    let app = next_test::app!();
    let (blog, root) = (app.get("/blog/gauge").await, app.get("/gauges").await);

    // Caught by the blog's error.rs, the root error.rs never sees it.
    assert_app_error_page(&blog);
    assert_eq!(blog.html().select("div.blog-error").len(), 1);
    assert!(
        blog.html().select(".root-error").is_empty(),
        "{}",
        blog.text()
    );

    assert_app_error_page(&root);
    let doc = root.html();
    assert_eq!(
        doc.select("body > div.root-error > p#error").text(),
        "invalid digit found in string"
    );
    assert!(doc.select("h1").is_empty(), "{doc}");
}

#[next_test::test]
async fn an_error_rs_that_fails_passes_its_failure_to_the_next_boundary_up() {
    let res = next_test::app!().get("/admin").await;

    assert_app_error_page(&res);
    let doc = res.html();
    assert_eq!(
        doc.select("body > div.root-error > p#error").text(),
        "invalid digit found in string"
    );
    assert!(doc.select(".admin-error").is_empty(), "{doc}");
}

#[next_test::test]
async fn an_async_error_rs_can_hold_the_error_across_an_await() {
    let res = next_test::app!().get("/feed").await;

    assert_app_error_page(&res);
    let doc = res.html();
    let caught = doc.select("body > div.feed-error[data-kind=parse]");
    assert_eq!(caught.text(), "Feed failed: invalid digit found in string");
}

#[next_test::test]
async fn a_failure_caught_inside_a_suspense_boundary_streams_in_as_its_content_and_stays_200() {
    let app = next_test::app!();
    let req = Request::get("/live/scores").body(()).unwrap();
    let mut res = app.open(req).await;
    assert_eq!(res.status(), 200);

    let shell = Document::parse(&frame(&mut res).await);
    assert_eq!(shell.select("p.loading").text(), "Loading scores…");
    assert!(shell.select(".scores-error").is_empty(), "{shell}");

    app.clock().advance(Duration::from_millis(30));
    let content = Document::parse(&frame(&mut res).await);
    assert_eq!(
        content.select("div.scores-error").text(),
        "Scores failed: invalid digit found in string"
    );
    assert!(content.select("h1").is_empty(), "{content}");
}

#[next_test::test]
async fn a_failure_caught_in_the_shell_is_a_500_even_while_other_boundaries_stream() {
    let app = next_test::app!();
    let req = Request::get("/stats").body(()).unwrap();
    let mut res = app.open(req).await;
    assert_eq!(res.status(), 500);

    let shell = Document::parse(&frame(&mut res).await);
    assert_eq!(
        shell.select("section.stats > div.stats-error").text(),
        "Stats failed: invalid digit found in string"
    );
    assert_eq!(
        shell.select("aside > p.loading").text(),
        "Loading visitors…"
    );

    app.clock().advance(Duration::from_millis(30));
    let content = Document::parse(&frame(&mut res).await);
    assert_eq!(content.select("p.visitors").text(), "42 visitors");
}

/// The next frame of `res`'s body, as text.
async fn frame(res: &mut StreamingResponse) -> String {
    let frame = res.frame().await.expect("the body ended");
    String::from_utf8(frame.to_vec()).expect("a UTF-8 frame")
}
