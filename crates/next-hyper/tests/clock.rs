//! The hyper Adapter's Clock: system time and tokio timers.

use std::time::{Duration, Instant, SystemTime};

use next_hyper::{Mode, platform};

#[test]
fn now_is_the_system_time() {
    let before = SystemTime::now();
    let now = platform(Mode::Production).clock().now();
    let after = SystemTime::now();
    assert!(
        before <= now && now <= after,
        "{now:?} not in {before:?}..={after:?}"
    );
}

#[tokio::test]
async fn sleep_waits_on_a_tokio_timer() {
    let start = Instant::now();
    platform(Mode::Production)
        .clock()
        .sleep(Duration::from_millis(20))
        .await;
    assert!(start.elapsed() >= Duration::from_millis(20));
}
