//! middleware.rs without a `MATCHER`: it runs on pages, route handlers and
//! unmatched URLs, never on `public/` files or `/_next/…`, and each outcome
//! and error does what it does in Next.

use fixture_middleware::Route;
use fixture_middleware::middleware::middleware;
use next::RequestKind;
use next::middleware::{Outcome, Target};
use std::time::Duration;

use next_test::{TestApp, TestEnv, request};

/// What the plain fn decides for `path`.
async fn decide(path: &str) -> next::Middleware {
    middleware(request::get(path).build())
        .await
        .expect("it decides")
}

#[next_test::test]
async fn a_test_asks_the_plain_fn_what_it_decided() {
    let next = decide("/about").await;
    assert_eq!(next.outcome(), Outcome::Next);
    assert_eq!(next.redirect_target(), None);
    assert_eq!(next.rewrite_target(), None);

    let redirect = decide("/redirect").await;
    assert_eq!(redirect.outcome(), Outcome::Redirect);
    assert_eq!(redirect.redirect_target(), Some(Route::About.into()));
    assert!(!redirect.is_permanent());
    assert!(decide("/redirect/permanent").await.is_permanent());
    assert_eq!(
        decide("/redirect/external").await.redirect_target(),
        Some(Target::from("https://example.com/elsewhere"))
    );

    let rewrite = decide("/old-about").await;
    assert_eq!(rewrite.outcome(), Outcome::Rewrite);
    assert_eq!(rewrite.rewrite_target(), Some(Route::About.into()));
    assert_eq!(
        decide("/rewrite").await.rewrite_target().unwrap().as_str(),
        "/search?q=rust&page=1"
    );

    assert_eq!(decide("/respond").await.outcome(), Outcome::Respond);
    assert!(
        middleware(request::get("/outcome/forbidden").build())
            .await
            .unwrap_err()
            .is::<next::Forbidden>()
    );
}

#[next_test::test]
async fn next_lets_pages_and_route_handlers_through() {
    let app = next_test::app!();

    let res = app.get("/").await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.html().select("h1").text(), "Home");

    let res = app.get("/api/whoami").await;
    assert_eq!(res.text(), "GET /api/whoami RouteHandler");

    // An unmatched URL still gets the app's 404.
    let res = app.get("/nowhere").await;
    assert_eq!(res.status(), 404);
    assert_eq!(res.html().select(".root-not-found").text(), "Nothing here");
}

#[next_test::test]
async fn public_files_and_framework_paths_never_reach_it() {
    let app = next_test::app!();

    let res = app.get("/robots.txt").await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.text(), "User-agent: *\n");

    let res = app.get("/_next/dev/client.js").await;
    assert_ne!(res.text(), "middleware saw it");
}

#[next_test::test]
async fn respond_sends_its_response_as_it_is() {
    let res = next_test::app!().get("/respond").await;

    assert_eq!(res.status(), 202);
    assert_eq!(res.headers()["x-answered-by"], "middleware");
    assert_eq!(res.text(), "answered by middleware");
}

#[next_test::test]
async fn redirect_sends_a_307_or_with_permanent_a_308() {
    let app = next_test::app!();

    let res = app.get("/redirect").await;
    assert_eq!(res.status(), 307);
    assert_eq!(res.headers()["location"], "/about");

    let res = app.get("/redirect/permanent").await;
    assert_eq!(res.status(), 308);
    assert_eq!(res.headers()["location"], "/about");

    let res = app.get("/redirect/external").await;
    assert_eq!(res.status(), 307);
    assert_eq!(res.headers()["location"], "https://example.com/elsewhere");
}

#[next_test::test]
async fn rewrite_shows_another_page_with_both_queries_the_targets_winning() {
    let app = next_test::app!();

    let res = app.get("/rewrite?page=2&sort=new").await;
    assert_eq!(res.status(), 200);
    let html = res.html();
    assert_eq!(html.select("h1").text(), "Search");
    assert_eq!(html.select("#q").text(), "rust");
    assert_eq!(html.select("#page").text(), "1");
    assert_eq!(html.select("#query").text(), "sort=new&q=rust&page=1");

    // A URL no page matches can be rewritten to one.
    let res = app.get("/old-about").await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.html().select("h1").text(), "About");
}

#[next_test::test]
async fn a_rewrite_keeps_the_kind_of_the_url_as_it_was_sent() {
    let app = next_test::app!();

    // `/rewrite/whoami` matches no route handler, so it's a document, even
    // rewritten to one; the handler sees the URL it was rewritten to.
    let res = app.get("/rewrite/whoami").await;
    assert_eq!(res.text(), "GET /api/whoami Document");

    let kind = |path: &'static str| {
        let app = app.clone();
        async move {
            app.request(request::get(path).header("x-show-kind", "1").build())
                .await
                .text()
                .to_owned()
        }
    };
    assert_eq!(kind("/about").await, format!("{:?}", RequestKind::Document));
    assert_eq!(kind("/nowhere").await, "Document");
    assert_eq!(kind("/api/whoami").await, "RouteHandler");
}

#[next_test::test]
async fn a_route_handler_rewritten_to_still_sets_its_cookies() {
    let res = next_test::app!().get("/rewrite/cookie").await;

    assert_eq!(res.text(), "cookie set");
    let cookies = res.cookies();
    assert_eq!(cookies.len(), 1, "{cookies:?}");
    assert_eq!((cookies[0].name(), cookies[0].value()), ("visited", "yes"));
}

#[next_test::test]
async fn a_rewrite_to_another_site_fails_with_a_500() {
    let res = next_test::app!().get("/rewrite/external").await;

    assert_eq!(res.status(), 500);
    let html = res.html();
    assert_eq!(html.select("h1").text(), "Something went wrong");
    assert!(
        html.select("#error")
            .text()
            .contains("isn't a path on this site"),
        "{}",
        res.text()
    );
}

#[next_test::test]
async fn not_found_forbidden_and_unauthorized_render_the_urls_boundary_page() {
    let app = next_test::app!();

    for (path, status, class) in [
        ("/outcome/not_found", 404, ".outcome-not_found"),
        ("/outcome/forbidden", 403, ".outcome-forbidden"),
        ("/outcome/unauthorized", 401, ".outcome-unauthorized"),
    ] {
        let res = app.get(path).await;
        assert_eq!(res.status(), status, "{path}");
        let html = res.html();
        assert!(!html.select(class).is_empty(), "{path}: {}", res.text());
        // The page never ran.
        assert!(!res.text().contains("Outcome page"), "{path}");
        assert!(res.text().contains("noindex"), "{path}");
    }

    // Whatever the method: the page isn't asked to answer it.
    let res = app
        .request(request::post("/outcome/forbidden").build())
        .await;
    assert_eq!(res.status(), 403);

    // Without middleware's outcome, the page renders.
    let res = app.get("/outcome/anything").await;
    assert_eq!(res.html().select("h1").text(), "Outcome page anything");
}

#[next_test::test]
async fn not_found_for_an_unmatched_url_renders_the_root_not_found_page() {
    let res = next_test::app!().get("/missing/not_found").await;

    assert_eq!(res.status(), 404);
    assert_eq!(res.html().select(".root-not-found").text(), "Nothing here");
}

#[next_test::test]
async fn an_outcome_for_a_route_handlers_url_is_a_bare_status() {
    let res = next_test::app!().get("/api/guarded").await;

    assert_eq!(res.status(), 403);
    assert!(res.bytes().is_empty());
}

#[next_test::test]
async fn a_redirect_error_redirects() {
    let res = next_test::app!().get("/outcome/redirect").await;

    assert_eq!(res.status(), 307);
    assert_eq!(res.headers()["location"], "/about");
}

#[next_test::test]
async fn any_other_error_is_a_500_through_global_error() {
    let res = next_test::app!().get("/outcome/failure").await;

    assert_eq!(res.status(), 500);
    let html = res.html();
    assert_eq!(
        html.select("body.global-error h1").text(),
        "Something went wrong"
    );
    assert!(
        html.select("#error")
            .text()
            .contains("the middleware broke"),
        "{}",
        res.text()
    );
}

#[next_test::test]
async fn it_reads_the_platform_and_the_request() {
    let app = next_test::app!(TestApp::builder().env(TestEnv::new().set("GREETING", "hello")));

    let res = app
        .request(request::get("/reach").cookie("flavor", "mint").build())
        .await;
    assert_eq!(res.text(), "hello, mint");
}

#[next_test::test]
async fn pages_it_lets_through_are_the_same_as_without_it() {
    let with = next_test::app!();
    let without = TestApp::new(fixture_middleware::__next_app().without_middleware());

    for path in [
        "/",
        "/about",
        "/search?q=x",
        "/outcome/x",
        "/nowhere",
        "/api/whoami",
    ] {
        let (a, b) = (with.get(path).await, without.get(path).await);
        assert_eq!(a.status(), b.status(), "{path}");
        assert_eq!(a.text(), b.text(), "{path}");
    }
}

#[next_test::test]
async fn a_test_asks_what_it_passes_on() {
    let tagged = decide("/tagged").await;
    assert_eq!(tagged.request_headers()["x-tag"], "from-middleware");
    assert_eq!(tagged.response_headers()["x-middleware"], "yes");
    let cookies = tagged.cookies();
    assert_eq!(cookies.len(), 1, "{cookies:?}");
    assert_eq!((cookies[0].name(), cookies[0].value()), ("flavor", "mint"));

    // A redirect takes response headers and cookies, but has no request to
    // pass headers on to.
    let redirect = decide("/tagged/redirect").await;
    assert!(redirect.request_headers().is_empty());
    assert_eq!(redirect.response_headers()["x-middleware"], "yes");
    assert_eq!(redirect.cookies().len(), 1);
}

/// The text of the element `id` in `res`'s document.
fn text_of(res: &next_test::TestResponse, id: &str) -> String {
    res.html().select(&format!("#{id}")).text()
}

#[next_test::test]
async fn pages_and_route_handlers_see_the_request_headers_it_sets() {
    let app = next_test::app!();

    // In place of the one the browser sent.
    let res = app
        .request(
            request::get("/tagged")
                .header("x-tag", "from-browser")
                .build(),
        )
        .await;
    assert_eq!(text_of(&res, "tag"), "from-middleware");

    let res = app.get("/api/tagged").await;
    assert_eq!(res.text(), "tag=from-middleware flavor=mint");

    // Rewritten, too.
    let res = app.get("/tagged/rewrite").await;
    assert_eq!(res.text(), "tag=from-middleware flavor=mint");
}

#[next_test::test]
async fn the_page_it_lets_through_sees_the_cookies_it_sets() {
    let res = next_test::app!()
        .request(
            request::get("/tagged")
                .cookie("flavor", "vanilla")
                .cookie("theme", "dark")
                .build(),
        )
        .await;

    assert_eq!(text_of(&res, "flavor"), "mint");
    assert_eq!(text_of(&res, "cookie-header"), "flavor=mint; theme=dark");
}

#[next_test::test]
async fn response_headers_and_cookies_go_on_a_streamed_page() {
    let app = next_test::app!();
    let mut res = app.open(request::get("/tagged/streamed").build()).await;

    // The head went with the Shell, while `Later` still waits on the Clock.
    assert_eq!(res.status(), 200);
    assert_eq!(res.headers()["x-accel-buffering"], "no");
    assert_eq!(res.headers()["x-middleware"], "yes");
    let cookies: Vec<_> = res.headers().get_all("set-cookie").iter().collect();
    assert_eq!(cookies, ["flavor=mint; Path=/"]);
    let shell = res.frame().await.expect("the Shell");
    assert!(!String::from_utf8_lossy(&shell).contains("later:"));

    // What renders after the Shell sees the request as it was passed on.
    app.clock().advance(Duration::from_millis(10));
    let mut rest = Vec::new();
    while let Some(frame) = res.frame().await {
        rest.extend_from_slice(&frame);
    }
    let rest = String::from_utf8(rest).unwrap();
    assert!(rest.contains("later: from-middleware"), "{rest}");
}

#[next_test::test]
async fn response_headers_and_cookies_go_on_a_route_handlers_response() {
    let res = next_test::app!().get("/api/tagged").await;

    assert_eq!(res.headers()["x-middleware"], "yes");
    // A header the handler sets itself wins.
    assert_eq!(res.headers()["x-served-by"], "handler");
    // Middleware's cookies go first, so the handler's win in a browser.
    let cookies: Vec<_> = res
        .cookies()
        .iter()
        .map(|c| format!("{}={}", c.name(), c.value()))
        .collect();
    assert_eq!(cookies, ["flavor=mint", "flavor=vanilla", "visited=yes"]);
}

#[next_test::test]
async fn response_headers_and_cookies_go_on_a_redirect() {
    let res = next_test::app!().get("/tagged/redirect").await;

    assert_eq!(res.status(), 307);
    assert_eq!(res.headers()["location"], "/about");
    assert_eq!(res.headers()["x-middleware"], "yes");
    let cookies = res.cookies();
    assert_eq!(cookies.len(), 1, "{cookies:?}");
    assert_eq!((cookies[0].name(), cookies[0].value()), ("flavor", "mint"));
}

#[next_test::test]
async fn a_header_that_cant_be_sent_fails_with_a_500() {
    let res = next_test::app!().get("/tagged/invalid").await;

    assert_eq!(res.status(), 500);
    assert!(
        text_of(&res, "error").contains("the response header `x-bad`"),
        "{}",
        res.text()
    );
}
