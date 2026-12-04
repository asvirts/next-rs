use next::{View, rsx};

pub fn unauthorized() -> impl View {
    rsx! { p { class: "outcome-unauthorized", "outcome unauthorized" } }
}
