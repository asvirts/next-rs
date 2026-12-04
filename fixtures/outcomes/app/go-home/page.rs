use crate::Route;

/// A temporary redirect through the helper.
pub fn page() -> next::Result<()> {
    Err(next::redirect(Route::About))
}
