use next::{NotFound, View, rsx};

use super::Params;

/// Returns NotFound directly for any slug but `hello`.
pub fn page(params: Params) -> next::Result<impl View> {
    if params.slug != "hello" {
        return Err(NotFound.into());
    }
    Ok(rsx! { h1 { "Hello, world" } })
}
