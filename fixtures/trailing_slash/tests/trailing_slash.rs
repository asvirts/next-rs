//! `trailing_slash = true` in next.toml: pages live at paths that end in
//! `/`, as in Next, and every `Route` is written that way.

use fixture_trailing_slash::Route;

#[next_test::test]
async fn a_path_without_a_slash_redirects_permanently_to_the_path_with_one() {
    let app = next_test::app!();

    let res = app.get("/about").await;
    assert_eq!(res.status(), 308);
    assert_eq!(res.headers()["location"], "/about/");

    let res = app.get("/blog/hello?ref=feed").await;
    assert_eq!(res.status(), 308);
    assert_eq!(res.headers()["location"], "/blog/hello/?ref=feed");
}

#[next_test::test]
async fn the_path_with_a_slash_renders_the_page() {
    let app = next_test::app!();

    let res = app.get("/about/").await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.html().select("h1").text(), "About");

    let res = app.get("/blog/hello%20world/").await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.html().select("h1").text(), "hello world");

    assert_eq!(app.get("/").await.status(), 200);
}

#[next_test::test]
async fn a_route_is_written_with_the_slash_in_links() {
    let doc = next_test::app!().get("/").await.html();

    assert_eq!(doc.select("a#home").attr("href"), Some("/"));
    assert_eq!(doc.select("a#about").attr("href"), Some("/about/"));
    assert_eq!(
        doc.select("a#post").attr("href"),
        Some("/blog/hello%20world/")
    );
    assert_eq!(
        doc.select("a#team").attr("href"),
        Some("/about/?tab=team#top")
    );
}

#[test]
fn a_route_displays_and_parses_with_the_slash() {
    assert_eq!(Route::About.to_string(), "/about/");
    assert_eq!(Route::Home.to_string(), "/");
    assert_eq!(Route::parse("/about/"), Some(Route::About));
    assert_eq!(Route::parse("/about"), None);
    let post = Route::BlogSlug { slug: "a/b".into() };
    assert_eq!(Route::parse(&post.to_string()), Some(post));
}

#[next_test::test]
async fn a_file_path_is_not_redirected() {
    let app = next_test::app!();

    let res = app.get("/file.txt").await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.text(), "A file\n");

    // With a slash after it, it goes to the path without one, as in Next.
    let res = app.get("/file.txt/").await;
    assert_eq!(res.status(), 308);
    assert_eq!(res.headers()["location"], "/file.txt");
}

#[next_test::test]
async fn a_well_known_path_is_not_redirected() {
    let res = next_test::app!().get("/.well-known/x").await;

    assert_eq!(res.status(), 200);
    assert_eq!(res.text(), "A well-known file\n");
}

#[next_test::test]
async fn a_public_file_without_a_dot_is_served_at_its_path_with_a_slash() {
    let app = next_test::app!();

    let res = app.get("/docs/intro").await;
    assert_eq!(res.status(), 308);
    assert_eq!(res.headers()["location"], "/docs/intro/");

    let res = app.get("/docs/intro/").await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.text(), "Docs without an extension\n");
}

#[next_test::test]
async fn an_unknown_path_redirects_then_gets_the_404() {
    let app = next_test::app!();

    let res = app.get("/no-such-page").await;
    assert_eq!(res.status(), 308);
    assert_eq!(res.headers()["location"], "/no-such-page/");

    assert_eq!(app.get("/no-such-page/").await.status(), 404);
}

#[next_test::test]
async fn the_redirect_never_leaves_the_site() {
    let res = next_test::app!().get("//evil.example/x").await;

    assert_eq!(res.status(), 308);
    assert_eq!(res.headers()["location"], "/evil.example/x/");
}
