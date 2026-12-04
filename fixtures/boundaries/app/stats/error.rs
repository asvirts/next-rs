use next::{Error, View, rsx};

pub fn error(error: &Error) -> impl View {
    rsx! { div { class: "stats-error", "Stats failed: {error}" } }
}
