use next::{Children, Suspense, View, rsx};

use crate::failures::Visitors;

/// A layout with a slow widget of its own, outside its Segment's Error
/// boundary.
pub fn layout(children: Children) -> impl View {
    rsx! {
        section { class: "stats",
            aside {
                Suspense { fallback: rsx! { p { class: "loading", "Loading visitors…" } },
                    Visitors {}
                }
            }
            {children}
        }
    }
}
