use next::{View, rsx};

/// Below the live Segment's loading boundary, so what it renders streams in
/// as that boundary's content.
pub fn not_found() -> impl View {
    rsx! { div { class: "games-not-found", "No such game." } }
}
