use next::{View, rsx};

/// Above the draft Segment's loading boundary, so NotFound from the draft
/// page reaches it after the Shell was sent.
pub fn not_found() -> impl View {
    rsx! { div { class: "posts-not-found", "No such post." } }
}
