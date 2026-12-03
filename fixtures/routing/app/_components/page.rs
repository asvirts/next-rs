//! A `page.rs` inside a `_private` folder is an ordinary module, not a page.

use next::{View, rsx};

/// Never served: `_components` is skipped for routing.
pub fn page() -> impl View {
    rsx! { h1 { "Private" } }
}
