//! `base_path = "/docs"` in next.toml: the whole app lives under `/docs`, as
//! in Next, and every `Route` is written with it.

use fixture_base_path::Route;
use fixture_base_path::middleware::middleware;
use next_test::request;

#[next_test::test]
async fn the_home_page_is_the_base_path_itself() {
    let res = next_test::app!().get("/docs").await;

    assert_eq!(res.status(), 200);
    assert_eq!(res.html().select("h1").text(), "Home");
}

#[next_test::test]
async fn pages_render_under_the_base_path() {
    let app = next_test::app!();

    let res = app.get("/docs/about").await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.html().select("h1").text(), "About");

    let res = app.get("/docs/blog/hello%20world").await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.html().select("h1").text(), "hello world");

    assert_eq!(app.get(Route::About).await.status(), 200);
}

#[next_test::test]
async fn a_path_outside_the_base_path_gets_the_built_in_404() {
    let app = next_test::app!();

    for path in ["/", "/about", "/docsabout", "/logo.png", "/api/hello"] {
        let res = app.get(path).await;
        assert_eq!(res.status(), 404, "{path}");
        // The built-in page, not the app's not_found.rs.
        assert!(res.html().select(".not-found").is_empty(), "{path}");
    }
}

#[next_test::test]
async fn an_unmatched_path_under_it_gets_the_apps_404() {
    let res = next_test::app!().get("/docs/no-such-page").await;

    assert_eq!(res.status(), 404);
    assert_eq!(res.html().select(".not-found").text(), "Not in the docs");
}

#[next_test::test]
async fn boundary_pages_work_under_it() {
    let res = next_test::app!().get("/docs/blog/gone").await;

    assert_eq!(res.status(), 404);
    assert_eq!(res.html().select(".not-found").text(), "Not in the docs");
    assert_eq!(
        res.html().select("a#about").attr("href"),
        Some("/docs/about")
    );
}

#[next_test::test]
async fn a_public_file_is_served_under_the_base_path_only() {
    let app = next_test::app!();

    let res = app.get("/docs/logo.png").await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.headers()["content-type"], "image/png");
    assert_eq!(res.text(), "A logo\n");

    assert_eq!(app.get("/logo.png").await.status(), 404);
}

#[next_test::test]
async fn a_route_handler_answers_under_it_and_sees_the_path_below_it() {
    let app = next_test::app!();

    let res = app.get("/docs/api/hello").await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.text(), "hello from /api/hello");
}

#[next_test::test]
async fn middleware_sees_the_path_below_it_and_the_uri_as_sent() {
    let res = next_test::app!().get("/docs/dashboard/whoami?x=1").await;

    assert_eq!(res.status(), 200);
    assert_eq!(
        res.text(),
        "path /dashboard/whoami uri /docs/dashboard/whoami?x=1"
    );
}

#[next_test::test]
async fn middleware_matches_below_it_and_redirects_to_a_prefixed_location() {
    let app = next_test::app!();

    let res = app.get("/docs/dashboard").await;
    assert_eq!(res.status(), 307);
    assert_eq!(res.headers()["location"], "/docs/login");

    let res = app
        .request(
            request::get(Route::Dashboard)
                .cookie("session", "abc")
                .build(),
        )
        .await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.html().select("h1").text(), "Dashboard");

    // `MATCHER` doesn't cover the login page.
    assert_eq!(app.get("/docs/login").await.status(), 200);
}

#[next_test::test]
async fn a_middleware_rewrite_to_a_route_stays_under_it() {
    let res = next_test::app!().get("/docs/dashboard/team").await;

    assert_eq!(res.status(), 200);
    assert_eq!(res.html().select("h1").text(), "About");
}

#[test]
fn a_test_calls_middleware_with_a_path_below_the_base_path() {
    assert_eq!(
        middleware(request::get("/dashboard").build()).redirect_target(),
        Some(Route::Login.into())
    );
}

#[next_test::test]
async fn a_redirect_to_a_route_goes_under_it() {
    let res = next_test::app!().get("/docs/old").await;

    assert_eq!(res.status(), 307);
    assert_eq!(res.headers()["location"], "/docs/about");
}

#[next_test::test]
async fn the_trailing_slash_redirect_stays_under_it() {
    let app = next_test::app!();

    let res = app.get("/docs/about/?q=1").await;
    assert_eq!(res.status(), 308);
    assert_eq!(res.headers()["location"], "/docs/about?q=1");

    let res = app.get("/docs/").await;
    assert_eq!(res.status(), 308);
    assert_eq!(res.headers()["location"], "/docs");
}

#[test]
fn a_route_displays_and_parses_with_the_base_path() {
    assert_eq!(Route::Home.to_string(), "/docs");
    assert_eq!(Route::About.to_string(), "/docs/about");
    assert_eq!(
        Route::About.query([("tab", "team")]).to_string(),
        "/docs/about?tab=team"
    );
    assert_eq!(Route::parse("/docs"), Some(Route::Home));
    assert_eq!(Route::parse("/docs/about"), Some(Route::About));
    assert_eq!(Route::parse("/about"), None);
    assert_eq!(Route::parse("/"), None);
    assert_eq!(Route::parse("/docs/"), None);
    assert_eq!(Route::parse("/docsabout"), None);
    let post = Route::BlogSlug { slug: "a/b".into() };
    assert_eq!(Route::parse(&post.to_string()), Some(post));
}

#[next_test::test]
async fn links_and_head_urls_carry_the_base_path() {
    let doc = next_test::app!().get(Route::About).await.html();

    assert_eq!(doc.select("a#home").attr("href"), Some("/docs"));
    assert_eq!(
        doc.select("a#post").attr("href"),
        Some("/docs/blog/hello%20world")
    );
    assert_eq!(
        doc.select("a#team").attr("href"),
        Some("/docs/about?tab=team#top")
    );
    assert_eq!(
        doc.select("link[rel=canonical]").attr("href"),
        Some("/docs/about")
    );
}

/// Every page of the app, as a visitor with a session reaches it.
fn pages() -> Vec<Route> {
    vec![
        Route::Home,
        Route::About,
        Route::BlogSlug {
            slug: "hello world".into(),
        },
        Route::Dashboard,
        Route::Login,
    ]
}

#[next_test::test]
async fn every_href_and_src_the_framework_writes_starts_with_the_base_path() {
    let app = next_test::app!();

    for route in pages() {
        let res = app
            .request(request::get(&route).cookie("session", "abc").build())
            .await;
        assert_eq!(res.status(), 200, "{route}");
        let doc = res.html();
        let urls: Vec<&str> = [
            doc.select("[href]").attrs("href"),
            doc.select("[src]").attrs("src"),
        ]
        .concat();
        assert!(!urls.is_empty(), "{route}");
        for url in urls {
            assert!(
                url == "/docs" || url.starts_with("/docs/") || url.starts_with("/docs?"),
                "{route}: {url}"
            );
        }
    }
}
