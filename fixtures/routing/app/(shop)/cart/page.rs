use next::{View, rsx};

use crate::app::_components::greeting::greeting;

pub fn page() -> impl View {
    rsx! { main { h1 { "Cart" } p { {greeting("shopper")} } } }
}
