use next::{View, rsx};

/// A slow page: it waits 30ms before it renders.
pub async fn page() -> impl View {
    crate::sleep_ms(30).await;
    rsx! { main { h1 { "Dashboard" } p { class: "done", "dashboard" } } }
}
