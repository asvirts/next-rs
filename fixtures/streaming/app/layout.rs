use next::{Children, View, rsx};

pub fn layout(children: Children) -> impl View {
    rsx! {
        html { lang: "en",
            head {
                meta { charset: "utf-8" }
                title { "Streaming" }
            }
            body {
                header { "root layout" }
                {children}
                footer { "end" }
            }
        }
    }
}
