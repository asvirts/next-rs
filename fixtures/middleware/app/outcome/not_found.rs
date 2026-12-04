use next::{View, rsx};

pub fn not_found() -> impl View {
    rsx! { p { class: "outcome-not_found", "outcome not_found" } }
}
