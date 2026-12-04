//! A fixture app whose pages stream: their slow parts sit in Suspense
//! boundaries, or below a Segment's `loading.rs`, and sleep on the Platform
//! Clock before they render.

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
