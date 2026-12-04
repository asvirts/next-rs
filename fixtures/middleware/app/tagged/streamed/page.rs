use next::{Suspense, View, rsx};

use crate::Later;

/// A page that streams: `Later` is still rendering when the Shell goes.
pub fn page() -> impl View {
    rsx! {
        h1 { "Streamed" }
        Suspense { fallback: rsx! { p { class: "loading", "Loading…" } },
            Later {}
        }
    }
}
