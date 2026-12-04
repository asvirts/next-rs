use next::{View, rsx};

use crate::failures::yield_now;

/// The blog's not-found boundary, async to show a not_found.rs may await.
pub async fn not_found() -> impl View {
    yield_now().await;
    rsx! { div { class: "blog-not-found", p { "No such post." } } }
}
