use next::{Error, View, rsx};

/// An Error boundary between the page and the vault's forbidden.rs, which
/// Forbidden goes past.
pub fn error(error: &Error) -> impl View {
    rsx! { div { class: "locked-error", "Locked failed: {error}" } }
}
