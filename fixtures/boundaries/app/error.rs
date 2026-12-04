use next::{Error, View, rsx};

/// The root Error boundary: it catches failures anywhere below the root
/// layout, and prints the error, which is only its digest in production.
pub fn error(error: &Error) -> impl View {
    rsx! {
        div { class: "root-error",
            h2 { "Something went wrong" }
            p { id: "error", "{error}" }
        }
    }
}
