use next::{View, rsx};

/// A slow page in a child Segment with no loading state of its own.
pub async fn page() -> impl View {
    crate::sleep_ms(30).await;
    rsx! { main { h1 { "Reports" } p { class: "done", "reports" } } }
}
