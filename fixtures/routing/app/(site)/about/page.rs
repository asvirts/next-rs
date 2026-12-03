use next::{View, rsx};

use super::team::members;

pub fn page() -> impl View {
    let [first, second] = members() else { unreachable!() };
    rsx! {
        main {
            h1 { "About" }
            ul { li { {*first} } li { {*second} } }
        }
    }
}
