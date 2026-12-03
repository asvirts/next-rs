//! A fixture app whose layouts, pages and components are async: each one
//! sleeps on the Platform Clock before it renders.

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
