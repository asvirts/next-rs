use next::{Children, View, rsx};

pub fn layout(children: Children) -> impl View {
    rsx! { section { class: "blog", nav { "blog layout" } {children} } }
}
