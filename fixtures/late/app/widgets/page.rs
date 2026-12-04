use next::{Suspense, View, rsx};

use crate::components::{Delayed, Gauge, Loading};

/// A widget that fails after 50ms, with a boundary nested in its content
/// and another beside it, both still loading when it fails, at 80ms.
pub fn page() -> impl View {
    rsx! {
        main {
            h1 { "Widgets" }
            Suspense { fallback: rsx! { Loading { label: "gauge" } },
                Gauge { ms: 50 }
                section { class: "inner",
                    Suspense { fallback: rsx! { Loading { label: "inner" } },
                        Delayed { ms: 80, label: "inner" }
                    }
                }
            }
            Suspense { fallback: rsx! { Loading { label: "chart" } },
                Delayed { ms: 80, label: "chart" }
            }
        }
    }
}
