//! A fixture app whose layouts and pages export `metadata`: title
//! templates, Open Graph and Twitter tags, Route-typed canonical URLs, and
//! `metadata` fns that are async, slow, or return NotFound, a Redirect or a
//! failure.

next::app!();

use std::time::Duration;

/// A blog post, as a page and its `metadata` both look it up.
pub struct Post {
    pub title: &'static str,
    pub summary: &'static str,
}

/// The post whose slug is `slug`, if there is one.
pub fn post(slug: &str) -> Option<Post> {
    (slug == "hello").then_some(Post {
        title: "Hello, world",
        summary: "The first post.",
    })
}

/// Sleeps for `ms` milliseconds on the Platform Clock.
pub async fn sleep_ms(ms: u64) {
    next::platform()
        .expect("route files run inside a request")
        .clock()
        .sleep(Duration::from_millis(ms))
        .await;
}
