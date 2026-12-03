use next::{View, rsx};

/// An async page: 20ms.
pub async fn page() -> impl View {
    crate::sleep_ms(20).await;
    rsx! { main { h1 { "Nested" } } }
}
