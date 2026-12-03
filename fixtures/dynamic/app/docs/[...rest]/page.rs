use next::{View, rsx};

use super::Params;

pub fn page(params: Params) -> impl View {
    let value = params.rest.join("|");
    rsx! { main { h1 { "Docs" } p { {value} } } }
}
