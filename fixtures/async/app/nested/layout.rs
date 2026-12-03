use next::{Children, View, rsx};

use crate::components::Delayed;

/// A sync layout with an async component beside its children. The component
/// sleeps 40ms, the longest of anything on `/nested`.
pub fn layout(children: Children) -> impl View {
    rsx! {
        section { class: "nested",
            aside { ul { Delayed { ms: 40, label: "nested component" } } }
            {children}
        }
    }
}
