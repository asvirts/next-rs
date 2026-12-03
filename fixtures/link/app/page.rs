use next::{Link, View, rsx};

use crate::Route;

pub fn page() -> impl View {
    let post = Route::BlogSlug {
        slug: "café & crêpes/2".into(),
    };
    rsx! {
        nav {
            Link { href: Route::About, id: "about", "About" }
            Link { href: post, id: "post", "A post" }
            Link {
                href: Route::Search.query([("q", "rust & wasm"), ("page", "2")]).hash("results"),
                id: "search",
                "Search"
            }
        }
    }
}
