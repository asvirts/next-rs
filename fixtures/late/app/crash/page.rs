use next::{Suspense, View, rsx};

use crate::components::{Gauge, Loading};

/// A widget that fails after 50ms, with no error.rs above it.
pub fn page() -> impl View {
    rsx! {
        main {
            h1 { "Crash" }
            Suspense { fallback: rsx! { Loading { label: "gauge" } },
                Gauge { ms: 50 }
            }
        }
    }
}
