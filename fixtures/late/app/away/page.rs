use next::{Suspense, View, rsx};

use crate::components::{Away, Loading};

/// A component that redirects after 50ms, inside a Suspense boundary.
pub fn page() -> impl View {
    rsx! {
        main {
            h1 { "Away" }
            Suspense { fallback: rsx! { Loading { label: "redirect" } },
                Away { ms: 50 }
            }
        }
    }
}
