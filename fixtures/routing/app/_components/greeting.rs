//! A helper in a `_private` folder: compiled, but never routed.

/// A greeting for `who`.
pub fn greeting(who: &str) -> String {
    format!("Hello, {who}")
}
