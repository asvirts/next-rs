use next::{View, rsx};

use crate::failures::{Gauge, sleep_ms};

/// A page that is still loading when the Shell is sent: it waits 30ms, then
/// fails.
pub async fn page() -> impl View {
    sleep_ms(30).await;
    rsx! { main { h1 { "Scores" } Gauge { reading: "offline" } } }
}
