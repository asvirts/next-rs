use next::{View, rsx};

use crate::failures::is_staff;

/// Staff only, and no one is staff: Forbidden through the helper.
pub fn page() -> next::Result<impl View> {
    if !is_staff() {
        return Err(next::forbidden());
    }
    Ok(rsx! { h1 { "Locked" } })
}
