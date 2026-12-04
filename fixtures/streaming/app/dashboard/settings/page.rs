use next::{View, rsx};

/// A slow page in a child Segment with a loading state of its own.
pub async fn page() -> impl View {
    crate::sleep_ms(30).await;
    rsx! { main { h1 { "Settings" } p { class: "done", "settings" } } }
}
