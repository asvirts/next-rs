//! A Suspense child that fails after the Shell was sent, caught by the
//! error.rs beside the page.

use next::{Suspense, View, rsx};

use crate::components::Gauge;

pub fn page() -> impl View {
    rsx! {
        main {
            h1 { "Late" }
            Suspense { fallback: rsx! { p { "Loading…" } },
                Gauge { ms: 50 }
            }
        }
    }
}
