use crate::Route;

/// A permanent redirect through the helper, to an Href.
pub fn page() -> next::Result<()> {
    Err(next::permanent_redirect(Route::Search.query([("q", "moved")])))
}
