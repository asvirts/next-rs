use next::{Link, View, rsx};

use crate::Route;

pub fn page() -> impl View {
    rsx! {
        nav {
            Link { href: Route::Home, id: "home", "Home" }
            Link { href: Route::About, id: "about", "About" }
            Link { href: Route::BlogSlug { slug: "hello world".into() }, id: "post", "A post" }
            Link { href: Route::About.query([("tab", "team")]).hash("top"), id: "team", "Team" }
        }
    }
}
