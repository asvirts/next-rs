use next::{Children, View, rsx};

/// The dashboard Segment's layout, which its loading state renders inside.
pub fn layout(children: Children) -> impl View {
    rsx! {
        nav { "dashboard layout" }
        section { class: "dashboard", {children} }
    }
}
