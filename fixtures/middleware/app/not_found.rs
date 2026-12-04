use next::{View, rsx};

pub fn not_found() -> impl View {
    rsx! { h1 { class: "root-not-found", "Nothing here" } }
}
