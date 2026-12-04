use next::{Suspense, View, rsx};

use crate::components::{Loading, Locked};

/// A component that returns Forbidden after 50ms, with no forbidden.rs
/// above it.
pub fn page() -> impl View {
    rsx! {
        main {
            h1 { "Vault" }
            Suspense { fallback: rsx! { Loading { label: "vault" } },
                Locked { ms: 50 }
            }
        }
    }
}
