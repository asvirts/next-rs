use next::{View, rsx};

pub fn forbidden() -> impl View {
    rsx! { p { class: "outcome-forbidden", "outcome forbidden" } }
}
