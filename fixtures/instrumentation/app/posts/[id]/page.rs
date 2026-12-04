//! A page that fails before the commit, with no error.rs above it.

use next::View;

use super::Params;

pub fn page(params: Params) -> next::Result<impl View> {
    Err::<(), _>(next::Error::msg(format!("post {} failed to load", params.id)))
}
