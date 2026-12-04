use next::{View, rsx};

use super::Params;

/// Where `/away` sends the visitor.
pub fn page(params: Params) -> impl View {
    rsx! { main { h1 { "Hello, " {params.name} } } }
}
