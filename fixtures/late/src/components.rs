//! Async Server components that finish, fail or return an outcome after a
//! while, and the fallbacks shown until they do.

use next::{View, component, rsx};

use crate::Route;

/// Sleeps for `ms`, then shows that the Shell is ready. The root layout
/// renders it outside any Suspense boundary, so it holds the Shell.
#[component]
pub async fn Stamp(ms: u64) -> impl View {
    crate::sleep_ms(ms).await;
    rsx! { p { class: "stamp", "ready" } }
}

/// Sleeps for `ms`, then shows its label.
#[component]
pub async fn Delayed(ms: u64, label: &'static str) -> impl View {
    crate::sleep_ms(ms).await;
    rsx! { p { class: "done", {label} } }
}

/// Sleeps for `ms`, then fails: its sensor reading doesn't parse.
#[component]
pub async fn Gauge(ms: u64) -> next::Result<impl View> {
    crate::sleep_ms(ms).await;
    let value: u32 = "offline".parse()?;
    Ok(rsx! { meter { value: value } })
}

/// Sleeps for `ms`, then finds nothing to show.
#[component]
pub async fn Missing(ms: u64) -> next::Result<impl View> {
    crate::sleep_ms(ms).await;
    Err::<(), _>(next::not_found())
}

/// Sleeps for `ms`, then finds the visitor may not see it.
#[component]
pub async fn Locked(ms: u64) -> next::Result<impl View> {
    crate::sleep_ms(ms).await;
    Err::<(), _>(next::forbidden())
}

/// Sleeps for `ms`, then sends the visitor to `/hello/zoë & co`.
#[component]
pub async fn Away(ms: u64) -> next::Result<impl View> {
    crate::sleep_ms(ms).await;
    Err::<(), _>(next::redirect(Route::HelloName {
        name: "zoë & co".into(),
    }))
}

/// What an error page says about `error`: the same in every mode, unlike
/// `{error}`, which is only a digest in production.
pub fn describe(error: &next::Error) -> &'static str {
    if error.is::<std::num::ParseIntError>() {
        "the gauge is offline"
    } else {
        "something else broke"
    }
}

/// What a boundary shows until its content has finished.
#[component]
pub fn Loading(label: &'static str) -> impl View {
    rsx! { p { class: "loading", "Loading " {label} "…" } }
}
