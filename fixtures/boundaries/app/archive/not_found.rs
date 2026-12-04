use next::{View, rsx};

pub fn not_found() -> impl View {
    rsx! { div { class: "archive-not-found", "No such archive." } }
}
