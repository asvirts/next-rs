use next::{Children, View, rsx};

pub fn layout(children: Children) -> impl View {
    rsx! { section { class: "widgets", nav { "widgets layout" } {children} } }
}
