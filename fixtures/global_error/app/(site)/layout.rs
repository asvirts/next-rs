use next::{Children, View, rsx};

/// The root layout of the pages that render.
pub fn layout(children: Children) -> impl View {
    rsx! {
        html { lang: "en",
            head { title { "Global error fixture" } }
            body { class: "site",
                header { "site layout" }
                {children}
            }
        }
    }
}
