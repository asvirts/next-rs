use next::{View, rsx};

/// No `metadata`: the root layout's default title applies.
pub fn page() -> impl View {
    rsx! { h1 { "Home" } }
}
