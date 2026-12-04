use next::{Children, View, rsx};

pub fn layout(children: Children) -> impl View {
    rsx! { section { class: "posts", nav { "posts layout" } {children} } }
}
