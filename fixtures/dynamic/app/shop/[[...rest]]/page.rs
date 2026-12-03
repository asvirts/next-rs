use next::{View, rsx};

use super::Params;

pub fn page(params: Params) -> impl View {
    let value = format!("{} {}", params.rest.len(), params.rest.join("|"));
    rsx! { main { h1 { "Shop" } p { {value} } } }
}
