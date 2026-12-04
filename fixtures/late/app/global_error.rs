use next::{Error, View, rsx};

use crate::components::describe;

/// The last-resort error page, for failures no error.rs catches. It writes
/// its own `html` and `body`.
pub fn global_error(error: &Error) -> impl View {
    rsx! {
        html { lang: "en",
            head { title { "Something went wrong" } }
            body {
                div { class: "global-error",
                    h1 { "Something went wrong" }
                    p { id: "error", {describe(error)} }
                }
            }
        }
    }
}
