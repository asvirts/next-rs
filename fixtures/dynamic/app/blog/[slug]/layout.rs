use next::{Children, View, rsx};

use super::Params;

pub fn layout(params: Params, children: Children) -> impl View {
    rsx! { article { "data-slug": params.slug, {children} } }
}
