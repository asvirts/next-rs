use next::{Children, Metadata, View, rsx};

/// A plain title, which, as in Next, leaves the Segments below with no
/// template to fill in.
pub fn metadata() -> Metadata {
    Metadata {
        title: Some("Team".into()),
        ..Default::default()
    }
}

pub fn layout(children: Children) -> impl View {
    rsx! { section { class: "team", {children} } }
}
