use next::{Error, View, rsx};

use crate::components::describe;

pub fn error(error: &Error) -> impl View {
    rsx! { div { class: "widgets-error", "Widgets failed: " {describe(error)} } }
}
