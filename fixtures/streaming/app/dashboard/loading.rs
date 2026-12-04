use next::{View, rsx};

/// Shown inside the dashboard layout while the dashboard's pages load.
pub fn loading() -> impl View {
    rsx! { p { class: "loading", "Loading dashboard…" } }
}
