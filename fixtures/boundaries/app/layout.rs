use next::{Children, View, rsx};

pub fn layout(children: Children) -> impl View {
    rsx! {
        html { lang: "en",
            head { title { "Boundaries fixture" } }
            body {
                header { "root layout" }
                {children}
                footer { "end" }
            }
        }
    }
}
