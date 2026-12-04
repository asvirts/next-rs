//! `next::env` and the Test Platform's Env: the process environment plus
//! `.env.test.local`, `.env.test` and `.env`, never `.env.local`, with
//! per-test overrides. References in the files are expanded.

use next::NoRequestContext;
use next_test::{TestApp, TestEnv};

#[test]
fn outside_a_request_env_is_an_error() {
    assert_eq!(next::env("GREETING"), Err(NoRequestContext));
}

#[next_test::test]
async fn pages_read_env_test_local_over_env_test_and_never_env_local() {
    let res = next_test::app!().get("/").await;
    assert_eq!(res.status(), 200);
    let html = res.html();
    assert_eq!(html.select("#greeting").text(), "from .env.test.local");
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
    assert_eq!(
        next::env("GREETING"),
        Ok(Some("from .env.test.local".to_owned()))
    );
    assert_eq!(next::env("FROM_DOT_ENV"), Ok(Some("yes".to_owned())));
    assert_eq!(next::env("ONLY_IN_LOCAL"), Ok(None));
}

#[next_test::test]
async fn env_files_are_parsed_as_next_parses_them() {
    let var = |name| next::env(name).unwrap();
    assert_eq!(var("UNQUOTED").as_deref(), Some("hello world"));
    assert_eq!(var("EXPORTED").as_deref(), Some("yes"));
    assert_eq!(var("SINGLE").as_deref(), Some("single #quoted"));
    assert_eq!(var("DOUBLE").as_deref(), Some("line one\nline two"));
    assert_eq!(var("BACKTICK").as_deref(), Some(r#"it's "both""#));
    assert_eq!(var("EMPTY").as_deref(), Some(""));
}

#[next_test::test]
async fn references_in_env_files_are_expanded() {
    assert_eq!(
        next::env("DATABASE_URL"),
        Ok(Some("postgres://db.internal/app".to_owned()))
    );
    let res = next_test::app!().get("/").await;
    assert_eq!(
        res.html().select("#database").text(),
        "postgres://db.internal/app"
    );
}

#[next_test::test]
async fn a_real_environment_variable_is_used_for_expansion_over_the_files() {
    assert_eq!(
        next::env("PACKAGE_URL"),
        Ok(Some("postgres://fixture-env/app".to_owned()))
    );
}

#[next_test::test]
async fn a_per_test_override_is_used_for_expansion() {
    let app = next_test::app!(TestApp::builder().env(TestEnv::new().set("DB_HOST", "localhost")));
    let res = app.get("/").await;
    assert_eq!(
        res.html().select("#database").text(),
        "postgres://localhost/app"
    );
}
