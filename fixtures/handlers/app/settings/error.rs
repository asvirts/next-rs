use next::{Error, View, rsx};

pub fn error(error: &Error) -> impl View {
    rsx! { p { id: "error", "{error}" } }
}
