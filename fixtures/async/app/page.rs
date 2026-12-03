use next::{View, rsx};

use crate::components::Delayed;

/// Sleeps 20ms, then renders components that sleep 25, 15 and 5ms, so they
/// finish in the opposite order to the one they appear in.
pub async fn page() -> impl View {
    crate::sleep_ms(20).await;
    rsx! {
        main {
            h1 { "Home" }
            ul {
                Delayed { ms: 25, label: "first" }
                Delayed { ms: 15, label: "second" }
                Delayed { ms: 5, label: "third" }
            }
        }
    }
}
