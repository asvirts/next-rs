use next::{View, rsx};

/// An async page under the dashboard's loading state that never waits.
pub async fn page() -> impl View {
    rsx! { main { h1 { "Fast" } p { class: "done", "fast" } } }
}
