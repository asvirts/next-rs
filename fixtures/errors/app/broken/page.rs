use next::{View, rsx};

pub fn page() -> impl View {
    rsx! { p { "inside a broken layout" } }
}
