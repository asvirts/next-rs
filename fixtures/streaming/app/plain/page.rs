use next::{View, rsx};

/// A page with no Suspense.
pub fn page() -> impl View {
    rsx! { main { h1 { "Plain" } } }
}
