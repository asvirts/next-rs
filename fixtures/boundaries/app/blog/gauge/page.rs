use next::{View, rsx};

use crate::failures::Gauge;

/// A failing widget under the blog's Error boundary.
pub fn page() -> impl View {
    rsx! { main { h1 { "Blog gauge" } Gauge { reading: "offline" } } }
}
