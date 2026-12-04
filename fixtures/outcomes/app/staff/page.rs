use next::{View, rsx};

/// Staff only, and no one is staff: Forbidden through the helper.
pub fn page() -> next::Result<impl View> {
    if !crate::posts::is_staff() {
        return Err(next::forbidden());
    }
    Ok(rsx! { h1 { "Staff" } })
}
