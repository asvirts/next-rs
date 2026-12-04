use next::{Children, View, rsx};

pub fn layout(children: Children) -> impl View {
    rsx! {
        html { lang: "en",
            head {
                title { "rsx fixture" }
            }
            body { {children} }
        }
    }
}
