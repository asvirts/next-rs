use next::{Redirect, View, rsx};

use super::Params;
use crate::Route;

/// Every legacy post lives under `/blog` now.
fn canonical(slug: &str) -> Result<(), Redirect> {
    Err(Redirect::permanent(Route::BlogSlug { slug: slug.into() }))
}

/// Redirects through `?` from a helper.
pub fn page(params: Params) -> next::Result<impl View> {
    canonical(&params.slug)?;
    Ok(rsx! { h1 { "Legacy" } })
}
