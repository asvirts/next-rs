use next::{View, rsx};

pub fn not_found() -> impl View {
    rsx! { div { class: "root-not-found", "Nothing lives here." } }
}
