//! `MATCHER` limits middleware to the paths it covers.

use fixture_middleware_matcher::Route;
use fixture_middleware_matcher::middleware::middleware;
use next::middleware::Outcome;
use next_test::request;

#[test]
fn a_test_calls_middleware_as_a_plain_fn() {
    assert_eq!(
        middleware(request::get("/dashboard").build()).redirect_target(),
        Some(Route::Login.into())
    );
    let signed_in = request::get("/dashboard").cookie("session", "abc").build();
    assert_eq!(middleware(signed_in).outcome(), Outcome::Next);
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

    let res = app
        .request(
            request::get("/dashboard/settings")
                .cookie("session", "abc")
                .build(),
        )
        .await;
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
