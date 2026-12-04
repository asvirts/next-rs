use next::{View, rsx};

use super::Params;

/// Never renders for the outcomes middleware returns in its place.
pub fn page(params: Params) -> impl View {
    let which = params.which;
    rsx! { h1 { "Outcome page {which}" } }
}
