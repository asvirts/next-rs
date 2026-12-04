use next::{View, rsx};

pub fn loading() -> impl View {
    rsx! { p { class: "loading", "Loading scores…" } }
}
