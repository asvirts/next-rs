use next::{Suspense, View, rsx};

use crate::components::{Delayed, Loading};

/// A boundary nested in another's content that finishes first: the inner
/// after 20ms, the outer after 40ms.
pub fn page() -> impl View {
    rsx! {
        main {
            h1 { "Nested" }
            Suspense { fallback: rsx! { Loading { label: "outer" } },
                Delayed { ms: 40, label: "outer" }
                section { class: "inner",
                    Suspense { fallback: rsx! { Loading { label: "inner" } },
                        Delayed { ms: 20, label: "inner" }
                    }
                }
            }
        }
    }
}
