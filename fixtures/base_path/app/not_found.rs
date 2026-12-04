use next::{View, rsx};

/// The app's 404, for NotFound and for URLs under /docs no page matches.
pub fn not_found() -> impl View {
    rsx! { h2 { class: "not-found", "Not in the docs" } }
}
