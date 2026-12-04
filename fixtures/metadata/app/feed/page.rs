use next::{Metadata, View, rsx};

/// A slow `metadata` below a loading state: the Shell waits 20ms for it,
/// while the page streams in later.
pub async fn metadata() -> Metadata {
    crate::sleep_ms(20).await;
    Metadata {
        title: Some("Feed".into()),
        ..Default::default()
    }
}

pub async fn page() -> impl View {
    crate::sleep_ms(50).await;
    rsx! { h1 { "Feed" } }
}
