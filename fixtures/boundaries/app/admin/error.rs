use next::{Error, View, rsx};

/// An error.rs that fails itself: its failure goes to the root error.rs.
pub fn error(error: &Error) -> next::Result<impl View> {
    let code: u16 = "admin".parse()?;
    Ok(rsx! { div { class: "admin-error", "{code}: {error}" } })
}
