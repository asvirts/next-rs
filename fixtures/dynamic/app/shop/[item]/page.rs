use next::{View, rsx};

use super::Params;

pub fn page(params: Params) -> impl View {
    let value = params.item;
    rsx! { main { h1 { "Item" } p { {value} } } }
}
