use next::{View, rsx};

pub fn not_found() -> impl View {
    rsx! { div { class: "feed-not-found", "No such feed." } }
}
