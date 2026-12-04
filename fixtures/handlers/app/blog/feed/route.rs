//! A route handler beside a dynamic page: `/blog/feed` is more specific than
//! `/blog/[slug]`.

pub fn get() -> &'static str {
    "the feed"
}
