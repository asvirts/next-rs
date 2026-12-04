use next::{Error, View, rsx};

/// Below the live Segment's loading boundary, so what it renders streams in
/// as that boundary's content.
pub fn error(error: &Error) -> impl View {
    rsx! { div { class: "scores-error", "Scores failed: {error}" } }
}
