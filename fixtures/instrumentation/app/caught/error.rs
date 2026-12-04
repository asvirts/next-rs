use next::{Error, View, rsx};

pub fn error(_error: &Error) -> impl View {
    rsx! { p { id: "caught", "Something went wrong" } }
}
