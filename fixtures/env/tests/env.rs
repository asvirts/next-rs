//! `next::env` and the Test Platform's Env: the process environment plus
//! `.env.test` and `.env`, never `.env.local`, with per-test overrides.

use next::NoRequestContext;
use next_test::{TestApp, TestEnv};

#[test]
fn outside_a_request_env_is_an_error() {
    assert_eq!(next::env("GREETING"), Err(NoRequestContext));
}

#[next_test::test]
async fn pages_read_env_test_over_env_and_never_env_local() {
    let res = next_test::app!().get("/").await;
    assert_eq!(res.status(), 200);
    let html = res.html();
    assert_eq!(html.select("#greeting").text(), "from .env.test");
    assert_eq!(html.select("#local").text(), "unset");
}

#[next_test::test]
async fn a_real_environment_variable_beats_the_files() {
    let res = next_test::app!().get("/").await;
    assert_eq!(res.html().select("#package").text(), "fixture-env");
}

#[next_test::test]
async fn a_per_test_override_beats_every_file() {
    let app = next_test::app!(TestApp::builder().env(TestEnv::new().set("GREETING", "overridden")));
    let res = app.get("/").await;
    assert_eq!(res.html().select("#greeting").text(), "overridden");
}

#[next_test::test]
async fn a_per_test_override_beats_a_real_environment_variable() {
    let app =
        next_test::app!(TestApp::builder().env(TestEnv::new().set("CARGO_PKG_NAME", "overridden")));
    let res = app.get("/").await;
    assert_eq!(res.html().select("#package").text(), "overridden");
}

#[next_test::test]
async fn next_test_test_installs_the_test_env() {
    assert_eq!(next::env("GREETING"), Ok(Some("from .env.test".to_owned())));
    assert_eq!(next::env("FROM_DOT_ENV"), Ok(Some("yes".to_owned())));
    assert_eq!(next::env("ONLY_IN_LOCAL"), Ok(None));
}
