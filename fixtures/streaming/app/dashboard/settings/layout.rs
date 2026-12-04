use next::{Children, View, rsx};

/// The settings Segment's layout, which its own loading state renders inside.
pub fn layout(children: Children) -> impl View {
    rsx! {
        section { class: "settings",
            h2 { "settings layout" }
            {children}
        }
    }
}
