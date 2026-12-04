use next::{Suspense, View, rsx};

use crate::components::{Delayed, Loading};

/// A boundary that finishes after 20ms, next to a component outside any
/// boundary that holds the Shell for 60ms.
pub fn page() -> impl View {
    rsx! {
        main {
            Delayed { ms: 60, label: "held" }
            Suspense { fallback: rsx! { Loading { label: "boundary" } },
                Delayed { ms: 20, label: "boundary" }
            }
        }
    }
}
