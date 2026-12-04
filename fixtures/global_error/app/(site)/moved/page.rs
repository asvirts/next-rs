use next::Redirect;

use crate::Route;

/// A Redirect goes past global_error.rs.
pub fn page() -> next::Result<()> {
    Err(Redirect::to(Route::Home).into())
}
