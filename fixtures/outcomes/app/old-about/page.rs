use next::Redirect;

use crate::Route;

/// Moved for now: a temporary Redirect, returned directly.
pub fn page() -> next::Result<()> {
    Err(Redirect::to(Route::About).into())
}
