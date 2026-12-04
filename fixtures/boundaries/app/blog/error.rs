use next::{Error, View, rsx};

use crate::failures::PostError;

/// The blog's Error boundary. It shows a specific message for the fixture's
/// own `PostError`, and the error itself for anything else.
pub fn error(error: &Error) -> impl View {
    let message = match error.downcast_ref::<PostError>() {
        Some(PostError::Unpublished(slug)) => format!("The post `{slug}` isn't published yet."),
        None => format!("The blog failed: {error}"),
    };
    rsx! { div { class: "blog-error", p { {message} } } }
}
