use next::{Suspense, View, rsx};

use crate::components::{Delayed, Loading};

/// Two boundaries that finish in the opposite order to the one they appear
/// in: the first after 50ms, the second after 20ms. Nothing outside them
/// waits, so the Shell is ready at once.
pub fn page() -> impl View {
    rsx! {
        main {
            h1 { "Home" }
            section { class: "first",
                Suspense { fallback: rsx! { Loading { label: "first" } },
                    Delayed { ms: 50, label: "first" }
                }
            }
            section { class: "second",
                Suspense { fallback: rsx! { Loading { label: "second" } },
                    Delayed { ms: 20, label: "second" }
                }
            }
        }
    }
}
