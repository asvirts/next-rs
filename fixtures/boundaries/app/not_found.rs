use next::{View, rsx};

/// The root not-found boundary: NotFound anywhere below the root layout that
/// no not_found.rs below caught, and every URL no page matches.
pub fn not_found() -> impl View {
    rsx! {
        div { class: "root-not-found",
            h2 { "Not found" }
            p { "Nothing lives here." }
        }
    }
}
