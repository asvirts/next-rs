use next::{Children, Link, View, rsx};

use crate::Route;

pub fn layout(children: Children) -> impl View {
    rsx! {
        html { lang: "en",
            head { title { "Base path" } }
            body {
                nav {
                    Link { href: Route::Home, id: "home", "Home" }
                    Link { href: Route::About, id: "about", "About" }
                    Link { href: Route::BlogSlug { slug: "hello world".into() }, id: "post", "A post" }
                    Link { href: Route::About.query([("tab", "team")]).hash("top"), id: "team", "Team" }
                    Link { href: Route::Dashboard, id: "dashboard", "Dashboard" }
                    Link { href: Route::Login, id: "login", "Log in" }
                }
                {children}
            }
        }
    }
}
