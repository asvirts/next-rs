//! Never runs: middleware returns Forbidden for its URL.

pub fn get() -> &'static str {
    "guarded"
}
