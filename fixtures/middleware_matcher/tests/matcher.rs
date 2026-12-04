//! `MATCHER` limits middleware to the paths it covers, and the user it
//! resolves reaches the pages and route handlers behind it.

use fixture_middleware_matcher::middleware::middleware;
use fixture_middleware_matcher::{Route, User};
use next::middleware::Outcome;
use next_test::{TestApp, request};

#[test]
fn a_test_calls_middleware_as_a_plain_fn() {
    let signed_out = middleware(request::get("/dashboard").build());
    assert_eq!(signed_out.redirect_target(), Some(Route::Login.into()));
    assert_eq!(signed_out.extension::<User>(), None);

    let signed_in = middleware(signed_in("/dashboard").build());
    assert_eq!(signed_in.outcome(), Outcome::Next);
    assert_eq!(
        signed_in.extension::<User>(),
        Some(&User { name: "ada".into() })
    );
}

/// A request for `path` from a visitor signed in as `ada`.
fn signed_in(path: &str) -> request::RequestBuilder {
    request::get(path).cookie("session", "ada")
}

#[next_test::test]
async fn pages_and_route_handlers_read_the_user_it_hands_on() {
    let app = next_test::app!();

    let res = app.request(signed_in("/dashboard").build()).await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.html().select("#user").text(), "Signed in as ada");

    let res = app.request(signed_in("/dashboard/me").build()).await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.text(), "ada");
}

#[next_test::test]
async fn without_middleware_there_is_no_user() {
    // A page middleware doesn't run on.
    let res = next_test::app!().request(signed_in("/login").build()).await;
    assert_eq!(res.html().select("#user").text(), "No user");

    // An app with no middleware at all.
    let app = TestApp::new(fixture_middleware_matcher::__next_app().without_middleware());
    let res = app.request(signed_in("/dashboard").build()).await;
    assert_eq!(res.html().select("#user").text(), "No user");
    let res = app.request(signed_in("/dashboard/me").build()).await;
    assert_eq!(res.text(), "nobody");
}

#[next_test::test]
async fn it_runs_on_the_paths_matcher_covers() {
    let app = next_test::app!();

    for path in ["/dashboard", "/dashboard/settings"] {
        let res = app.get(path).await;
        assert_eq!(res.status(), 307, "{path}");
        assert_eq!(res.headers()["location"], "/login", "{path}");
    }

    // The trailing-slash redirect comes first.
    let res = app.get("/dashboard/").await;
    assert_eq!(res.status(), 308);
    assert_eq!(res.headers()["location"], "/dashboard");

    let res = app.request(signed_in("/dashboard/settings").build()).await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.html().select("h1").text(), "Settings");
}

#[next_test::test]
async fn it_runs_nowhere_else() {
    let app = next_test::app!();

    assert_eq!(app.get("/").await.status(), 200);
    assert_eq!(app.get("/login").await.status(), 200);
    assert_eq!(app.get("/dashboardx").await.status(), 404);
}
