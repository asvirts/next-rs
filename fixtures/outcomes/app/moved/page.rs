use next::Redirect;

use crate::Route;

/// Moved for good: a permanent Redirect, returned directly.
pub fn page() -> next::Result<()> {
    Err(Redirect::permanent(Route::About).into())
}
