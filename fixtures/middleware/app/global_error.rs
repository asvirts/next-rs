use next::{Error, View, rsx};

pub fn global_error(error: &Error) -> impl View {
    rsx! {
        html { lang: "en",
            head { title { "Something went wrong" } }
            body { class: "global-error",
                h1 { "Something went wrong" }
                p { id: "error", "{error}" }
            }
        }
    }
}
