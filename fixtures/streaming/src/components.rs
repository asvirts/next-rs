//! Async Server components, and the fallbacks shown while they run.

use next::{View, component, rsx};

/// Sleeps for `ms`, then shows its label.
#[component]
pub async fn Delayed(ms: u64, label: &'static str) -> impl View {
    crate::sleep_ms(ms).await;
    rsx! { p { class: "done", {label} } }
}

/// Sleeps for `ms`, then shows the `GREETING` environment variable, read
/// after the Shell has been sent.
#[component]
pub async fn Greeting(ms: u64) -> impl View {
    crate::sleep_ms(ms).await;
    let greeting = next::env("GREETING")
        .expect("a boundary renders inside the request")
        .unwrap_or_default();
    rsx! { p { class: "greeting", {greeting} } }
}

/// What a boundary shows until its content has finished.
#[component]
pub fn Loading(label: &'static str) -> impl View {
    rsx! { p { class: "loading", "Loading " {label} "…" } }
}
