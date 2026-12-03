use next::{Link, View, rsx};

use crate::Route;

pub fn page() -> impl View {
    let post = Route::BlogSlug {
        slug: "café & crêpes/2".into(),
    };
    let current = "current";
    rsx! {
        nav {
            Link {
                href: Route::About,
                id: "about",
                class: "nav {current}",
                aria_current: "page",
                title: r#"About "us""#,
                hidden: false,
                strong { "About" }
                " us"
            }
            Link { href: post, id: "post", "A post" }
            Link {
                href: Route::Search.query([("q", "rust & wasm"), ("page", "2")]).hash("results"),
                id: "search",
                "data-testid": "search-link",
                "data-count": 2,
                "Search"
            }
        }
    }
}
