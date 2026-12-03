use next::{View, rsx};

pub fn page() -> impl View {
    rsx! { main { h1 { "Getting started" } } }
}
