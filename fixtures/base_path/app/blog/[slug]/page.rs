use next::{View, rsx};

use super::Params;

/// Every post but `gone` exists.
pub fn page(params: Params) -> next::Result<impl View> {
    if params.slug == "gone" {
        return Err(next::not_found());
    }
    Ok(rsx! { h1 { {params.slug} } })
}
