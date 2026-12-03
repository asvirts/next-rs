use next::{View, rsx};

use super::Params;

pub fn page(params: Params) -> impl View {
    rsx! { main { h1 { "Post" } p { {params.slug} } } }
}
