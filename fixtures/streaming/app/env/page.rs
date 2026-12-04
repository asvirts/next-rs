use next::{Suspense, View, rsx};

use crate::components::{Greeting, Loading};

/// A boundary that reads the environment after the Shell has been sent.
pub fn page() -> impl View {
    rsx! {
        main {
            Suspense { fallback: rsx! { Loading { label: "greeting" } },
                Greeting { ms: 20 }
            }
        }
    }
}
