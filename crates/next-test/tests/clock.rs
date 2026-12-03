//! The Test Clock: it moves only when the test advances it, and sleeps wake
//! once it passes their deadline.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, Wake, Waker};
use std::time::Duration;

use next_server::Clock as _;
use next_test::TestClock;

/// A waker that records whether it was woken.
#[derive(Default)]
struct Flag(AtomicBool);

impl Wake for Flag {
    fn wake(self: Arc<Self>) {
        self.0.store(true, Ordering::SeqCst);
    }
}

impl Flag {
    fn take(&self) -> bool {
        self.0.swap(false, Ordering::SeqCst)
    }
}

fn poll(fut: &mut Pin<Box<dyn Future<Output = ()> + Send>>, flag: &Arc<Flag>) -> Poll<()> {
    let waker = Waker::from(flag.clone());
    fut.as_mut().poll(&mut Context::from_waker(&waker))
}

#[test]
fn a_sleep_wakes_once_the_clock_passes_its_deadline() {
    let clock = TestClock::new();
    let flag = Arc::new(Flag::default());
    let mut sleep = clock.sleep(Duration::from_secs(10));

    assert!(poll(&mut sleep, &flag).is_pending());

    clock.advance(Duration::from_secs(9));
    assert!(!flag.take(), "woken before its deadline");
    assert!(poll(&mut sleep, &flag).is_pending());

    clock.advance(Duration::from_secs(2));
    assert!(flag.take(), "not woken after its deadline");
    assert!(poll(&mut sleep, &flag).is_ready());
}

#[test]
fn a_sleep_wakes_when_the_clock_reaches_its_deadline_exactly() {
    let clock = TestClock::new();
    let flag = Arc::new(Flag::default());
    let mut sleep = clock.sleep(Duration::from_millis(500));
    assert!(poll(&mut sleep, &flag).is_pending());

    clock.advance(Duration::from_millis(500));
    assert!(flag.take());
    assert!(poll(&mut sleep, &flag).is_ready());
}

#[test]
fn a_zero_sleep_is_ready_at_once() {
    let clock = TestClock::new();
    let flag = Arc::new(Flag::default());
    let mut sleep = clock.sleep(Duration::ZERO);
    assert!(poll(&mut sleep, &flag).is_ready());
}

#[test]
fn a_sleep_counts_from_when_it_was_made() {
    let clock = TestClock::new();
    let flag = Arc::new(Flag::default());
    let mut sleep = clock.sleep(Duration::from_secs(10));
    clock.advance(Duration::from_secs(10));
    assert!(poll(&mut sleep, &flag).is_ready());
}

#[test]
fn clones_share_one_clock() {
    let clock = TestClock::new();
    let start = clock.now();
    clock.clone().advance(Duration::from_secs(3));
    assert_eq!(clock.now(), start + Duration::from_secs(3));
}
