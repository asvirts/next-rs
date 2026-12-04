//! A Suspense child that fails after the Shell was sent, with no error.rs
//! above it, so the built-in 500 replaces the body.

use next::{Suspense, View, rsx};

use crate::components::Gauge;

pub fn page() -> impl View {
    rsx! {
        main {
            h1 { "Late crash" }
            Suspense { fallback: rsx! { p { "Loading…" } },
                Gauge { ms: 50 }
            }
        }
    }
}
