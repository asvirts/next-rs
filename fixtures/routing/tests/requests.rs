//! How the app answers requests that aren't a plain GET of a page.

use fixture_routing::Route;
use http::{Method, Request};

fn request(method: Method, path: &str) -> Request<()> {
    Request::builder()
        .method(method)
        .uri(path)
        .body(())
        .unwrap()
}

#[next_test::test]
async fn a_trailing_slash_redirects_permanently_to_the_path_without_it() {
    let res = next_test::app!().get("/about/").await;

    assert_eq!(res.status(), 308);
    assert_eq!(res.headers()["location"], "/about");
}

#[next_test::test]
async fn the_trailing_slash_redirect_keeps_the_query() {
    let res = next_test::app!().get("/docs/getting-started/?tab=2").await;

    assert_eq!(res.status(), 308);
    assert_eq!(res.headers()["location"], "/docs/getting-started?tab=2");
}

#[next_test::test]
async fn the_trailing_slash_redirect_never_leaves_the_site() {
    let res = next_test::app!().get("//evil.example/").await;

    assert_eq!(res.status(), 308);
    assert_eq!(res.headers()["location"], "/evil.example");
}

#[next_test::test]
async fn the_home_page_is_not_redirected() {
    assert_eq!(next_test::app!().get("/").await.status(), 200);
}

#[next_test::test]
async fn an_unknown_url_gets_the_built_in_404_document() {
    let res = next_test::app!().get("/no-such-page").await;

    assert_eq!(res.status(), 404);
    assert_eq!(res.headers()["content-type"], "text/html; charset=utf-8");
    assert!(res.text().starts_with("<!DOCTYPE html>"), "{}", res.text());
    let doc = res.html();
    assert_eq!(doc.select("h1").text(), "404");
    assert_eq!(
        doc.select(r#"head > meta[name="robots"]"#).attr("content"),
        Some("noindex"),
        "{doc}"
    );
    // It's standalone: none of the app's layouts wrap it. The root layouts
    // are in Route groups, so `(site)/not_found.rs` isn't used either.
    assert!(doc.select("body.site, body.shop").is_empty());
    assert!(doc.select(".site-not-found").is_empty(), "{doc}");
}

#[next_test::test]
async fn a_url_under_a_route_group_name_is_unknown() {
    assert_eq!(next_test::app!().get("/shop/cart").await.status(), 404);
}

#[next_test::test]
async fn a_post_to_a_page_gets_405_with_allow() {
    let res = next_test::app!()
        .request(request(Method::POST, "/about"))
        .await;

    assert_eq!(res.status(), 405);
    assert_eq!(res.headers()["allow"], "GET, HEAD");
    assert_eq!(res.text(), "");
}

#[next_test::test]
async fn a_post_to_an_unknown_url_gets_404() {
    let res = next_test::app!()
        .request(request(Method::POST, "/no-such-page"))
        .await;
    assert_eq!(res.status(), 404);
}

#[next_test::test]
async fn head_gets_the_get_status_and_headers_with_no_body() {
    let app = next_test::app!();
    for path in ["/about", "/no-such-page", "/about/"] {
        let get = app.get(path).await;
        let head = app.request(request(Method::HEAD, path)).await;

        assert_eq!(head.status(), get.status(), "{path}");
        assert_eq!(head.headers(), get.headers(), "{path}");
        assert_eq!(head.text(), "", "{path}");
    }
}

#[next_test::test]
async fn get_accepts_a_route_by_reference() {
    let route = Route::Docs;
    assert_eq!(next_test::app!().get(&route).await.status(), 200);
}
