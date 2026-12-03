use next::{View, rsx};

use super::Params;
use crate::posts::find_post;

/// Returns NotFound through `?` from a helper for a slug with no post.
pub fn page(params: Params) -> next::Result<impl View> {
    let title = find_post(&params.slug)?;
    Ok(rsx! { h1 { {title} } })
}
