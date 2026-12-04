use next::{Metadata, View, rsx};

pub fn metadata() -> Metadata {
    Metadata {
        title: Some("Shop".into()),
        ..Default::default()
    }
}

pub fn page() -> impl View {
    rsx! { h1 { "Shop" } }
}
