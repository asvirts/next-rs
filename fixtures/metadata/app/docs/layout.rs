use next::metadata::Title;
use next::{Children, Metadata, View, rsx};

/// A template for the docs' sub-pages, which its own Segment's page doesn't
/// get, as in Next.
pub fn metadata() -> Metadata {
    Metadata {
        title: Some(Title::template("%s · Docs", "Docs")),
        ..Default::default()
    }
}

pub fn layout(children: Children) -> impl View {
    rsx! { section { class: "docs", {children} } }
}
