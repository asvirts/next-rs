use next::{Children, View, rsx};

pub fn layout(children: Children) -> impl View {
    rsx! {
        div { class: "docs",
            nav { "Docs menu" }
            {children}
        }
    }
}
