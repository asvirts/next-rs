use next::{View, rsx};

pub fn page() -> impl View {
    rsx! { h1 { "Latest docs" } }
}
