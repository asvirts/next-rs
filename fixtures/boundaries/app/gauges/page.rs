use next::{View, rsx};

use crate::failures::Gauge;

/// A failing widget directly under the root Error boundary.
pub fn page() -> impl View {
    rsx! { main { h1 { "Gauges" } Gauge { reading: "offline" } } }
}
