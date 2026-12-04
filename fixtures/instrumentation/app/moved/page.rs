//! A Redirect, which isn't a failure.

use next::View;

use crate::Route;

pub fn page() -> next::Result<impl View> {
    Err::<(), _>(next::redirect(Route::Home))
}
