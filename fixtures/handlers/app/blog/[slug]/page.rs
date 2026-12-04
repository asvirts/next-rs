use next::{View, rsx};

use super::Params;

pub fn page(params: Params) -> impl View {
    rsx! { h1 { "Post {params.slug}" } }
}
