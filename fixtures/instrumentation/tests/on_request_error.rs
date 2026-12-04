//! `on_request_error` is given each failure once, whether it happens before
//! the commit or after it, in a page, Suspense content, `metadata`, a route
//! handler or middleware, with the route it happened in and its digest.
//! NotFound and a Redirect aren't failures and aren't given to it. And
//! `init` runs once per test process, however many apps a test builds.

mod common;

use std::sync::atomic::Ordering;

use fixture_instrumentation::{INIT_RUNS, Report, reports_for};
use http::Request;
use next::instrumentation::RouteType;

/// The one report for `path`, whose error is `error`.
fn the_report(path: &str, error: &str) -> Report {
    let reports = reports_for(path);
    assert_eq!(reports.len(), 1, "{path}: {reports:#?}");
    let report = reports.into_iter().next().unwrap();
    assert!(report.error.contains(error), "{path}: {report:#?}");
    assert_eq!(report.digest, report.error_digest, "{path}");
    report
}

#[test]
fn init_runs_once_per_test_process() {
    let app = next_test::app!();
    let _another = next_test::app!();
    assert_eq!(common::get(&app, "/").status(), 200);
    assert_eq!(INIT_RUNS.load(Ordering::SeqCst), 1);
}

#[test]
fn a_page_failing_before_the_commit_is_reported_as_a_render_failure_in_its_route() {
    let res = common::get(&next_test::app!(), "/posts/1");
    assert_eq!(res.status(), 500);

    let report = the_report("/posts/1", "post 1 failed to load");
    assert_eq!(report.route_path, "/posts/[id]");
    assert_eq!(report.route_type, RouteType::Render);
}

#[test]
fn a_failure_an_error_rs_catches_is_reported_once() {
    let res = common::get(&next_test::app!(), "/caught");
    assert_eq!(res.status(), 500);
    assert_eq!(res.html().select("#caught").len(), 1, "{}", res.text());

    let report = the_report("/caught", "the caught page failed");
    assert_eq!(report.route_path, "/caught");
    assert_eq!(report.route_type, RouteType::Render);
}

#[test]
fn suspense_content_failing_after_the_commit_is_reported_once() {
    let res = common::get(&next_test::app!(), "/late");
    assert_eq!(res.status(), 200, "the Shell was sent first");
    assert_eq!(res.html().select("#late-error").len(), 1, "{}", res.text());

    let report = the_report("/late", "invalid digit");
    assert_eq!(report.route_path, "/late");
    assert_eq!(report.route_type, RouteType::Render);
}

#[test]
fn suspense_content_failing_after_the_commit_with_no_error_rs_is_reported_once() {
    let res = common::get(&next_test::app!(), "/late-crash");
    assert_eq!(res.status(), 200, "the Shell was sent first");

    let report = the_report("/late-crash", "invalid digit");
    assert_eq!(report.route_path, "/late-crash");
    assert_eq!(report.route_type, RouteType::Render);
}

#[test]
fn a_failing_metadata_is_reported_as_a_render_failure() {
    let res = common::get(&next_test::app!(), "/described");
    assert_eq!(res.status(), 500);

    let report = the_report("/described", "the metadata failed");
    assert_eq!(report.route_path, "/described");
    assert_eq!(report.route_type, RouteType::Render);
}

#[test]
fn a_failing_route_handler_is_reported_as_a_route_handler_failure() {
    let res = common::get(&next_test::app!(), "/api/7");
    assert_eq!(res.status(), 500);

    let report = the_report("/api/7", "item 7 failed to load");
    assert_eq!(report.route_path, "/api/[id]");
    assert_eq!(report.route_type, RouteType::RouteHandler);
}

#[test]
fn a_route_handler_s_response_failing_to_convert_is_reported_once() {
    let res = common::get(&next_test::app!(), "/api/json");
    assert_eq!(res.status(), 500);

    let report = the_report("/api/json", "key must be a string");
    assert_eq!(report.route_path, "/api/json");
    assert_eq!(report.route_type, RouteType::RouteHandler);
}

#[test]
fn failing_middleware_is_reported_as_a_middleware_failure_in_the_route_it_ran_for() {
    let app = next_test::app!();
    let req = |path: &str| Request::get(path).header("x-fail", "1").body(()).unwrap();
    let step = std::time::Duration::from_millis(1);

    let res = common::send_stepping(&app, req("/posts/9"), step);
    assert_eq!(res.status(), 500);
    let report = the_report("/posts/9", "the middleware failed");
    assert_eq!(report.route_path, "/posts/[id]");
    assert_eq!(report.route_type, RouteType::Middleware);

    let res = common::send_stepping(&app, req("/nowhere"), step);
    assert_eq!(res.status(), 500);
    let report = the_report("/nowhere", "the middleware failed");
    assert_eq!(report.route_path, "/_not-found", "Next's name for no route");
    assert_eq!(report.route_type, RouteType::Middleware);
}

#[test]
fn not_found_and_a_redirect_are_not_reported() {
    let app = next_test::app!();
    assert_eq!(common::get(&app, "/missing").status(), 404);
    assert_eq!(common::get(&app, "/moved").status(), 307);
    assert_eq!(common::get(&app, "/no/such/page").status(), 404);
    assert!(reports_for("/missing").is_empty());
    assert!(reports_for("/moved").is_empty());
    assert!(reports_for("/no/such/page").is_empty());
}
