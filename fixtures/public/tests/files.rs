//! Files in the fixture's `public/` folder, served at the site root through
//! TestApp.

use http::Request;

/// The fixture's favicon: a 1×1 ICO, read here independently of the app.
const FAVICON: &[u8] = include_bytes!("../public/favicon.ico");

#[next_test::test]
async fn serves_favicon_ico_as_an_icon() {
    let res = next_test::app!().get("/favicon.ico").await;

    assert_eq!(res.status(), 200);
    assert_eq!(res.headers()["content-type"], "image/x-icon");
    assert_eq!(res.bytes(), FAVICON);
}

#[next_test::test]
async fn serves_robots_txt_as_utf8_text() {
    let res = next_test::app!().get("/robots.txt").await;

    assert_eq!(res.status(), 200);
    assert_eq!(res.headers()["content-type"], "text/plain; charset=utf-8");
    assert_eq!(res.text(), "User-agent: *\nAllow: /\n");
}

#[next_test::test]
async fn serves_a_nested_file_at_its_path_under_the_root() {
    let res = next_test::app!().get("/images/logo.svg").await;

    assert_eq!(res.status(), 200);
    assert_eq!(res.headers()["content-type"], "image/svg+xml");
    assert!(res.text().starts_with("<svg "), "{}", res.text());
}

#[next_test::test]
async fn decodes_the_path_before_looking_up_a_file() {
    let res = next_test::app!().get("/docs/read%20me.txt").await;

    assert_eq!(res.status(), 200);
    assert_eq!(res.text(), "Read me, with a space in my name.\n");
}

#[next_test::test]
async fn public_files_get_no_long_lived_cache_headers() {
    // They aren't content-hashed, so a browser must check for a new version,
    // as Next does.
    let res = next_test::app!().get("/robots.txt").await;

    assert_eq!(res.headers()["cache-control"], "public, max-age=0");
}

#[next_test::test]
async fn head_gets_the_headers_without_the_body() {
    let req = Request::head("/robots.txt").body(()).unwrap();
    let res = next_test::app!().request(req).await;

    assert_eq!(res.status(), 200);
    assert_eq!(res.headers()["content-type"], "text/plain; charset=utf-8");
    assert_eq!(res.text(), "");
}

#[next_test::test]
async fn pages_are_still_routed_and_missing_files_are_404() {
    let app = next_test::app!();

    let home = app.get("/").await;
    assert_eq!(home.status(), 200);
    assert_eq!(home.html().select("h1").text(), "Home");

    assert_eq!(app.get("/missing.txt").await.status(), 404);
    // A folder isn't a file.
    assert_eq!(app.get("/images").await.status(), 404);
}

#[next_test::test]
async fn paths_cannot_climb_out_of_public() {
    let app = next_test::app!();

    for path in [
        "/../Cargo.toml",
        "/images/../../Cargo.toml",
        "/%2E%2E/Cargo.toml",
        "/images%2F..%2F..%2FCargo.toml",
        "/..%5CCargo.toml",
    ] {
        assert_eq!(app.get(path).await.status(), 404, "{path}");
    }
}

#[next_test::test]
async fn a_post_to_a_file_answers_405_allowing_get_and_head() {
    let app = next_test::app!();

    for method in ["POST", "PUT", "DELETE"] {
        let req = Request::builder()
            .method(method)
            .uri("/robots.txt")
            .body(())
            .unwrap();
        let res = app.request(req).await;

        assert_eq!(res.status(), 405, "{method}");
        assert_eq!(res.headers()["allow"], "GET, HEAD", "{method}");
        assert!(res.bytes().is_empty(), "{method}");
    }
}
