use next::{View, rsx};

/// The settings Segment's own loading state. It's async, as a loading state
/// may be.
pub async fn loading() -> impl View {
    rsx! { p { class: "loading", "Loading settings…" } }
}
