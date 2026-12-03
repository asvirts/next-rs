//! Swapping one Platform slot with `TestApp::builder()`.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use next::server::{BoxFuture, Clock};
use next_test::{TestApp, TestClock};

/// A clock stopped at one instant.
struct Stopped(SystemTime);

impl Clock for Stopped {
    fn now(&self) -> SystemTime {
        self.0
    }

    fn sleep(&self, _: Duration) -> BoxFuture<'static, ()> {
        Box::pin(std::future::pending())
    }
}

#[next_test::test]
async fn a_swapped_in_clock_is_the_one_pages_read() {
    let app = next_test::app!(
        TestApp::builder().clock(Stopped(UNIX_EPOCH + Duration::from_secs(1_000_000_000)))
    );
    let res = app.get("/").await;
    assert_eq!(res.html().select("#now").text(), "1000000000");
}

#[next_test::test]
async fn a_swapped_in_test_clock_is_the_one_app_clock_moves() {
    let clock = TestClock::starting_at(UNIX_EPOCH + Duration::from_secs(7));
    let app = next_test::app!(TestApp::builder().clock(clock));
    assert_eq!(app.get("/").await.html().select("#now").text(), "7");

    app.clock().advance(Duration::from_secs(3));
    assert_eq!(app.get("/").await.html().select("#now").text(), "10");
}

#[next_test::test]
#[should_panic(expected = "isn't a TestClock")]
async fn app_clock_panics_when_the_clock_was_swapped_for_another_kind() {
    let app = next_test::app!(TestApp::builder().clock(Stopped(UNIX_EPOCH)));
    app.clock();
}
