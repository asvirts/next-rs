//! Reaching the Platform ambiently, inside and outside a request.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use next::NoRequestContext;
use next_test::{TestApp, TestClock};

#[test]
fn outside_a_request_platform_is_an_error() {
    assert_eq!(next::platform().unwrap_err(), NoRequestContext);
}

#[next_test::test]
async fn next_test_test_installs_a_test_platform() {
    let now = next::platform()
        .expect("#[next_test::test] installs a Platform")
        .clock()
        .now();
    assert_eq!(now, UNIX_EPOCH + Duration::from_secs(1_767_225_600));
}

#[tokio::test]
async fn with_platform_installs_the_given_platform_while_the_future_runs() {
    let clock = TestClock::starting_at(UNIX_EPOCH + Duration::from_secs(42));
    let platform = next_test::test_platform().clock(clock).build();

    assert_eq!(next::platform().unwrap_err(), NoRequestContext);
    let now =
        next_test::with_platform(platform, async { next::platform().unwrap().clock().now() }).await;
    assert_eq!(now, UNIX_EPOCH + Duration::from_secs(42));
    assert_eq!(next::platform().unwrap_err(), NoRequestContext);
}

#[tokio::test]
async fn plain_tokio_test_works_with_test_app() {
    let app: TestApp = next_test::app!();
    let res = app.get("/").await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.html().select("#now").text(), "1767225600");
    let start: SystemTime = app.clock().now();
    assert_eq!(start, UNIX_EPOCH + Duration::from_secs(1_767_225_600));
}
