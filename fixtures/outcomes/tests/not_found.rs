//! NotFound, from a page or a nested component, directly, through `?` or
//! through `next::not_found()`, renders the built-in 404 in an app with no not_found.rs: the same
//! standalone document, marked `noindex`, that an unmatched URL gets.

use next_test::{TestApp, TestResponse};

/// Asserts `res` is the framework's built-in 404, byte for byte the
/// document an unmatched URL gets.
async fn assert_built_in_404(app: &TestApp, res: &TestResponse) {
    assert_eq!(res.status(), 404, "{}", res.text());
    assert_eq!(res.headers()["content-type"], "text/html; charset=utf-8");
    let unmatched = app.get("/no-such-page").await;
    assert_eq!(unmatched.status(), 404);
    assert_eq!(res.text(), unmatched.text());
    let doc = res.html();
    assert_eq!(doc.select("h1").text(), "404");
    assert!(doc.select("body.app-root").is_empty(), "{}", res.text());
    assert_eq!(
        doc.select(r#"head > meta[name="robots"]"#).attr("content"),
        Some("noindex"),
        "{doc}"
    );
}

#[next_test::test]
async fn a_known_slug_renders_its_post() {
    let res = next_test::app!().get("/blog/hello").await;

    assert_eq!(res.status(), 200, "{}", res.text());
    assert_eq!(res.html().select("h1").text(), "Hello, world");
}

#[next_test::test]
async fn a_page_returning_not_found_for_an_unknown_slug_is_the_built_in_404() {
    let app = next_test::app!();
    let res = app.get("/blog/nope").await;

    assert_built_in_404(&app, &res).await;
}

#[next_test::test]
async fn a_nested_component_returning_not_found_is_the_built_in_404() {
    let app = next_test::app!();
    let res = app.get("/featured").await;

    assert_built_in_404(&app, &res).await;
    assert!(!res.text().contains("Featured"), "{}", res.text());
}

#[next_test::test]
async fn not_found_through_question_mark_from_a_helper_is_the_built_in_404() {
    let app = next_test::app!();
    assert_eq!(app.get("/posts/hello").await.status(), 200);

    let res = app.get("/posts/nope").await;

    assert_built_in_404(&app, &res).await;
}

#[next_test::test]
async fn ok_or_else_with_the_not_found_helper_is_the_built_in_404() {
    let app = next_test::app!();
    let found = app.get("/notes/first").await;
    assert_eq!(found.status(), 200, "{}", found.text());
    assert_eq!(found.html().select("h1").text(), "The first note");

    let res = app.get("/notes/nope").await;

    assert_built_in_404(&app, &res).await;
}
