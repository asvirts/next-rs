use next::metadata::Title;
use next::{Metadata, View, rsx};

/// An absolute title skips the root layout's template.
pub fn metadata() -> Metadata {
    Metadata {
        title: Some(Title::absolute("Legal notices")),
        ..Default::default()
    }
}

pub fn page() -> impl View {
    rsx! { h1 { "Legal" } }
}
