use next::{Error, View, rsx};

use crate::components::describe;

/// Inside the scores Segment's loading boundary, so its region arrives in
/// that boundary's content.
pub fn error(error: &Error) -> impl View {
    rsx! { div { class: "live-error", "Live scores failed: " {describe(error)} } }
}
