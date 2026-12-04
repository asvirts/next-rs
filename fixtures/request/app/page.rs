use next::{Link, View, rsx};

use crate::Route;

pub fn page() -> impl View {
    rsx! {
        main {
            Link { href: Route::Search.query([("q", "rust")]), "Search" }
        }
    }
}
