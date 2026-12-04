use next::{Suspense, View, rsx};

use crate::components::{Gauge, Loading};

/// A page that takes 20ms, under the scores Segment's loading state, with a
/// widget that fails after 50ms.
pub async fn page() -> impl View {
    crate::sleep_ms(20).await;
    rsx! {
        main {
            h1 { "Live scores" }
            Suspense { fallback: rsx! { Loading { label: "gauge" } },
                Gauge { ms: 50 }
            }
        }
    }
}
