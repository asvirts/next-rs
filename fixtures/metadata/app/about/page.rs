use next::{Metadata, View, rsx};

/// A sync `metadata` with no params.
pub fn metadata() -> Metadata {
    Metadata {
        title: Some("About".into()),
        ..Default::default()
    }
}

pub fn page() -> impl View {
    rsx! { h1 { "About" } }
}
