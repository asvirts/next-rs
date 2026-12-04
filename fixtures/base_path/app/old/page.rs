use crate::Route;

/// Moved to the about page.
pub fn page() -> next::Result<()> {
    Err(next::redirect(Route::About))
}
