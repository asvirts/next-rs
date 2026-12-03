use next::Redirect;

use crate::Route;

/// Redirects to an Href with a query and a hash.
pub fn page() -> next::Result<()> {
    let target = Route::Search.query([("q", "rust lang")]).hash("results");
    Err(Redirect::to(target).into())
}
