//! A Redirect to a Route or an Href, from a page or a nested component,
//! directly, through `?` or through `next::redirect()` and
//! `next::permanent_redirect()`: 307 by default, 308 when permanent, with the
//! encoded target in `Location`.

use next_test::TestResponse;

/// Asserts `res` redirects to `location` with `status`, and has no body.
fn assert_redirect(res: &TestResponse, status: u16, location: &str) {
    assert_eq!(res.status(), status, "{}", res.text());
    assert_eq!(res.headers()["location"], location);
    assert_eq!(res.text(), "");
}

#[next_test::test]
async fn a_redirect_to_a_route_is_a_307_to_its_path() {
    let res = next_test::app!().get("/old-about").await;

    assert_redirect(&res, 307, "/about");
}

#[next_test::test]
async fn a_permanent_redirect_is_a_308() {
    let res = next_test::app!().get("/moved").await;

    assert_redirect(&res, 308, "/about");
}

#[next_test::test]
async fn a_redirect_to_an_href_carries_its_query_and_hash() {
    let res = next_test::app!().get("/find").await;

    assert_redirect(&res, 307, "/search?q=rust+lang#results");
}

#[next_test::test]
async fn a_redirect_through_question_mark_from_a_helper_carries_the_encoded_route() {
    let res = next_test::app!().get("/legacy/caf%C3%A9").await;

    assert_redirect(&res, 308, "/blog/caf%C3%A9");
}

#[next_test::test]
async fn a_nested_component_returning_a_redirect_redirects_the_page() {
    let res = next_test::app!().get("/account").await;

    assert_redirect(&res, 307, "/");
}

#[next_test::test]
async fn the_redirect_helper_is_a_307_to_the_routes_path() {
    let res = next_test::app!().get("/go-home").await;

    assert_redirect(&res, 307, "/about");
}

#[next_test::test]
async fn the_permanent_redirect_helper_is_a_308_to_the_href() {
    let res = next_test::app!().get("/relocated").await;

    assert_redirect(&res, 308, "/search?q=moved");
}
