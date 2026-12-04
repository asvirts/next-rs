//! A fixture app with Late outcomes: Suspense content, or a page under a
//! `loading.rs`, that returns NotFound, Forbidden or a Redirect, or fails,
//! once the Shell has been sent. The root layout holds every Shell for 10ms,
//! so moving the Clock in one step lands those outcomes before the commit
//! instead.

pub mod components;

next::app!();

use std::time::Duration;

/// Sleeps for `ms` milliseconds on the Platform Clock.
pub async fn sleep_ms(ms: u64) {
    next::platform()
        .expect("components render inside a request")
        .clock()
        .sleep(Duration::from_millis(ms))
        .await;
}
