//! Result pages and the built-in 500, driven through TestApp, where errors
//! show their full message.

use next_test::TestResponse;

/// Asserts `res` is the framework's built-in 500, standalone rather than
/// inside the app's root layout, showing `messages`.
fn assert_server_error(res: &TestResponse, messages: &[&str]) {
    assert_eq!(res.status(), 500, "{}", res.text());
    assert_eq!(res.headers()["content-type"], "text/html; charset=utf-8");
    let doc = res.html();
    assert_eq!(doc.select("title").text(), "500: Internal Server Error");
    assert!(
        doc.select("body.app-root").is_empty(),
        "the 500 is wrapped in the app's layout: {}",
        res.text()
    );
    let shown = doc.select("pre").text();
    for message in messages {
        assert!(shown.contains(message), "missing `{message}` in {shown:?}");
    }
}

#[next_test::test]
async fn a_result_page_that_succeeds_renders_normally() {
    let res = next_test::app!().get("/").await;

    assert_eq!(res.status(), 200, "{}", res.text());
    assert_eq!(res.html().select("body.app-root > h1").text(), "3 widgets");
}

#[next_test::test]
async fn a_page_that_fails_with_question_mark_is_a_500_with_the_full_error() {
    let res = next_test::app!().get("/failing").await;

    assert_server_error(
        &res,
        &[
            "couldn't load the dashboard",
            "the database refused the connection",
        ],
    );
}

#[next_test::test]
async fn a_nested_component_that_fails_is_a_500() {
    let res = next_test::app!().get("/nested").await;

    assert_server_error(&res, &["invalid digit found in string"]);
    assert!(!res.text().contains("Sensors"), "{}", res.text());
}

#[next_test::test]
async fn a_layout_that_fails_is_a_500() {
    let res = next_test::app!().get("/broken").await;

    assert_server_error(&res, &["number too large to fit in target type"]);
    assert!(
        !res.text().contains("inside a broken layout"),
        "{}",
        res.text()
    );
}

#[next_test::test]
async fn test_error_pages_load_no_dev_script() {
    let res = next_test::app!().get("/failing").await;

    assert!(res.html().select("script").is_empty(), "{}", res.text());
}
