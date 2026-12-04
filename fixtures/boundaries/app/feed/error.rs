use next::{Error, View, rsx};

use crate::failures::yield_now;

/// An async error.rs that holds the borrowed error across an `.await`, and
/// returns a view that still borrows it.
pub async fn error(error: &Error) -> impl View {
    let kind = if error.is::<std::num::ParseIntError>() { "parse" } else { "other" };
    yield_now().await;
    rsx! { div { class: "feed-error", data_kind: kind, "Feed failed: {error}" } }
}
