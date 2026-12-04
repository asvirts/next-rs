use next::{Suspense, View, rsx};

use crate::components::{Delayed, Loading};

/// A boundary that takes long enough on a real clock for its chunk to reach
/// a client well after the Shell.
pub fn page() -> impl View {
    rsx! {
        main {
            h1 { "Slow" }
            Suspense { fallback: rsx! { Loading { label: "slow" } },
                Delayed { ms: 1000, label: "slow" }
            }
        }
    }
}
