//! `app/global_error.rs`: the last resort for a failure no error.rs caught,
//! including a root layout's own. It replaces the root layout, so it renders
//! the whole document.

use next_test::TestResponse;

/// Asserts that `res` is a 500 whose whole document is global_error.rs,
/// with no root layout around it, showing `message` as `{error}`.
fn assert_global_error(res: &TestResponse, message: &str) {
    assert_eq!(res.status(), 500, "{}", res.text());
    assert_eq!(res.headers()["content-type"], "text/html; charset=utf-8");
    let doc = res.html();
    assert_eq!(doc.select("title").text(), "Something went wrong", "{doc}");
    assert_eq!(doc.select("html").len(), 1, "{doc}");
    assert_eq!(
        doc.select("html[lang=en] > body.global-error > h1").text(),
        "Something went wrong"
    );
    assert_eq!(doc.select("body > p#error").text(), message, "{doc}");
    assert!(doc.select("header").is_empty(), "{doc}");
    assert!(res.text().starts_with("<!DOCTYPE html>"), "{}", res.text());
}

#[next_test::test]
async fn a_page_that_doesnt_fail_renders_normally() {
    let res = next_test::app!().get("/").await;

    assert_eq!(res.status(), 200, "{}", res.text());
    let doc = res.html();
    assert_eq!(doc.select("body.site > header").text(), "site layout");
    assert_eq!(doc.select("h1").text(), "Home");
}

#[next_test::test]
async fn a_failing_page_with_no_error_rs_above_it_renders_global_error_rs() {
    let res = next_test::app!().get("/failing").await;

    assert_global_error(&res, "invalid digit found in string");
    assert!(res.html().select("body.site").is_empty(), "{}", res.text());
}

#[next_test::test]
async fn a_failing_root_layout_renders_global_error_rs_as_the_whole_document() {
    let res = next_test::app!().get("/dashboard").await;

    assert_global_error(&res, "number too large to fit in target type");
    assert!(!res.text().contains("Dashboard"), "{}", res.text());
}

#[next_test::test]
async fn not_found_goes_past_global_error_rs_to_the_built_in_404() {
    let res = next_test::app!().get("/missing").await;

    assert_eq!(res.status(), 404, "{}", res.text());
    let doc = res.html();
    assert_eq!(
        doc.select("title").text(),
        "404: This page could not be found"
    );
    assert_eq!(
        doc.select(r#"meta[name="robots"]"#).attr("content"),
        Some("noindex"),
        "{doc}"
    );
}

#[next_test::test]
async fn forbidden_goes_past_global_error_rs_to_the_built_in_403() {
    let res = next_test::app!().get("/staff").await;

    assert_eq!(res.status(), 403, "{}", res.text());
    let doc = res.html();
    assert_eq!(
        doc.select("title").text(),
        "403: This page could not be accessed"
    );
    assert_eq!(
        doc.select(r#"meta[name="robots"]"#).attr("content"),
        Some("noindex"),
        "{doc}"
    );
}

#[next_test::test]
async fn a_redirect_goes_past_global_error_rs() {
    let res = next_test::app!().get("/moved").await;

    assert_eq!(res.status(), 307, "{}", res.text());
    assert_eq!(res.headers()["location"], "/");
}

#[next_test::test]
async fn a_global_error_rs_that_fails_falls_back_to_the_built_in_500() {
    let res = next_test::app!().get("/unrenderable").await;

    assert_eq!(res.status(), 500, "{}", res.text());
    let doc = res.html();
    assert_eq!(doc.select("title").text(), "500: Internal Server Error");
    assert!(
        doc.select("pre")
            .text()
            .contains("global_error.rs couldn't render the error"),
        "{doc}"
    );
    assert!(doc.select(".global-error").is_empty(), "{doc}");
}

#[next_test::test]
async fn test_responses_from_global_error_rs_load_no_dev_script() {
    let res = next_test::app!().get("/failing").await;

    assert!(res.html().select("script").is_empty(), "{}", res.text());
}
