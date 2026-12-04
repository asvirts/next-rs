use next::{Suspense, View, rsx};

use crate::components::{Delayed, Loading};

/// Three boundaries nested in each other, each finishing after the one
/// around it: the outer after 20ms, the middle after 40ms and the inner
/// after 60ms.
pub fn page() -> impl View {
    rsx! {
        main {
            h1 { "Staged" }
            Suspense { fallback: rsx! { Loading { label: "outer" } },
                Delayed { ms: 20, label: "outer" }
                section { class: "middle",
                    Suspense { fallback: rsx! { Loading { label: "middle" } },
                        Delayed { ms: 40, label: "middle" }
                        section { class: "inner",
                            Suspense { fallback: rsx! { Loading { label: "inner" } },
                                Delayed { ms: 60, label: "inner" }
                            }
                        }
                    }
                }
            }
        }
    }
}
