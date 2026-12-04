//! Forbidden and Unauthorized, as the types or through `next::forbidden()`
//! and `next::unauthorized()`, render the built-in 403 and 401 in an app
//! with no forbidden.rs or unauthorized.rs: standalone documents like the
//! built-in 404, in Next's wording, marked `noindex`.

use next_test::TestResponse;

/// Asserts `res` is a built-in standalone page with `status`, saying
/// `message`, outside the app's layout and marked `noindex`.
fn assert_built_in(res: &TestResponse, status: u16, message: &str) {
    assert_eq!(res.status(), status, "{}", res.text());
    assert_eq!(res.headers()["content-type"], "text/html; charset=utf-8");
    let doc = res.html();
    let message = message.trim_end_matches('.');
    assert_eq!(doc.select("title").text(), format!("{status}: {message}"));
    assert_eq!(doc.select("h1").text(), status.to_string());
    assert_eq!(doc.select("p").text(), format!("{message}."));
    assert!(doc.select("body.app-root").is_empty(), "{doc}");
    assert_eq!(
        doc.select(r#"head > meta[name="robots"]"#).attr("content"),
        Some("noindex"),
        "{doc}"
    );
}

#[next_test::test]
async fn forbidden_from_the_helper_is_the_built_in_403() {
    let res = next_test::app!().get("/staff").await;

    assert_built_in(&res, 403, "This page could not be accessed.");
    assert!(!res.text().contains("Staff"), "{}", res.text());
}

#[next_test::test]
async fn unauthorized_through_question_mark_is_the_built_in_401() {
    let res = next_test::app!().get("/inbox").await;

    assert_built_in(&res, 401, "You're not authorized to access this page.");
}
