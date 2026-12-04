//! Not-found boundaries: a Segment's `not_found.rs` replaces its region when
//! anything inside it returns NotFound, renders inside the layouts above it
//! with a 404, and is what an unmatched URL gets.

use std::time::Duration;

use http::{Method, Request};
use next_test::{Document, StreamingResponse, TestResponse};

/// Asserts that `res` is a 404 whose document is the app's own, inside the
/// root layout, marked `noindex`, rather than the built-in 404.
fn assert_app_not_found_page(res: &TestResponse) {
    assert_eq!(res.status(), 404, "{}", res.text());
    let doc = res.html();
    assert_eq!(doc.select("title").text(), "Boundaries fixture", "{doc}");
    assert_eq!(
        doc.select(r#"head > meta[name="robots"]"#).attr("content"),
        Some("noindex"),
        "{doc}"
    );
    assert_eq!(doc.select("body > header").text(), "root layout", "{doc}");
    assert_eq!(doc.select("body > footer").text(), "end", "{doc}");
}

#[next_test::test]
async fn a_page_returning_not_found_renders_its_segments_not_found_rs_inside_the_layouts() {
    let res = next_test::app!().get("/blog/missing").await;

    assert_app_not_found_page(&res);
    let doc = res.html();
    assert_eq!(doc.select("section.blog > nav").text(), "blog layout");
    assert_eq!(
        doc.select("section.blog > div.blog-not-found > p").text(),
        "No such post."
    );
    assert!(doc.select("h1").is_empty(), "{doc}");
    assert!(doc.select(".root-not-found").is_empty(), "{doc}");
}

#[next_test::test]
async fn not_found_from_a_layout_goes_to_the_parents_not_found_rs_not_its_own() {
    let res = next_test::app!().get("/archive").await;

    assert_app_not_found_page(&res);
    let doc = res.html();
    assert_eq!(
        doc.select("body > div.root-not-found > p").text(),
        "Nothing lives here."
    );
    assert!(doc.select(".archive-not-found").is_empty(), "{doc}");
    assert!(doc.select("section.archive").is_empty(), "{doc}");
}

#[next_test::test]
async fn not_found_goes_past_an_error_rs_to_the_nearest_not_found_rs() {
    let res = next_test::app!().get("/feed/gone").await;

    assert_app_not_found_page(&res);
    let doc = res.html();
    assert_eq!(doc.select("body > div.root-not-found").len(), 1, "{doc}");
    assert!(doc.select(".feed-error").is_empty(), "{doc}");
}

#[next_test::test]
async fn a_not_found_rs_that_fails_passes_its_failure_to_the_error_rs_around_it() {
    let res = next_test::app!().get("/blog/hidden").await;

    assert_eq!(res.status(), 500, "{}", res.text());
    let doc = res.html();
    assert_eq!(
        doc.select("section.blog > div.blog-error > p").text(),
        "The blog failed: invalid digit found in string"
    );
    assert!(doc.select(r#"meta[name="robots"]"#).is_empty(), "{doc}");
}

#[next_test::test]
async fn an_unmatched_url_renders_the_root_not_found_rs_inside_the_root_layout() {
    let res = next_test::app!().get("/no-such-page").await;

    assert_app_not_found_page(&res);
    let doc = res.html();
    assert_eq!(
        doc.select("body > div.root-not-found > h2").text(),
        "Not found"
    );
    // The root layout's `head` gets one `noindex`, and nothing else is added.
    assert_eq!(doc.select(r#"meta[name="robots"]"#).len(), 1, "{doc}");
}

#[next_test::test]
async fn an_unmatched_url_gets_the_apps_404_whatever_the_method() {
    let app = next_test::app!();
    let post = Request::builder()
        .method(Method::POST)
        .uri("/no-such-page")
        .body(())
        .unwrap();

    let res = app.request(post).await;

    assert_app_not_found_page(&res);
    assert_eq!(res.html().select("div.root-not-found").len(), 1);
}

#[next_test::test]
async fn not_found_caught_inside_a_suspense_boundary_streams_in_as_its_content_and_stays_200() {
    let app = next_test::app!();
    let req = Request::get("/live/games").body(()).unwrap();
    let mut res = app.open(req).await;
    assert_eq!(res.status(), 200);

    let shell = Document::parse(&frame(&mut res).await);
    assert_eq!(shell.select("p.loading").text(), "Loading scores…");
    assert!(shell.select(".games-not-found").is_empty(), "{shell}");

    app.clock().advance(Duration::from_millis(30));
    let content = Document::parse(&frame(&mut res).await);
    assert_eq!(
        content.select("div.games-not-found").text(),
        "No such game."
    );
    assert!(content.select(".root-not-found").is_empty(), "{content}");
}

/// The next frame of `res`'s body, as text.
async fn frame(res: &mut StreamingResponse) -> String {
    let frame = res.frame().await.expect("the body ended");
    String::from_utf8(frame.to_vec()).expect("a UTF-8 frame")
}
