//! Async Server components.

use std::time::UNIX_EPOCH;

use next::{View, component, rsx};

/// Sleeps for `ms`, then shows its label and the Platform Clock's time in
/// milliseconds, read after the sleep.
#[component]
pub async fn Delayed(ms: u64, label: &'static str) -> impl View {
    crate::sleep_ms(ms).await;
    let now = next::platform()
        .expect("an async component reads the Platform after it awaits")
        .clock()
        .now()
        .duration_since(UNIX_EPOCH)
        .expect("the clock is after 1970")
        .as_millis();
    rsx! { li { class: "delayed", data_now: now, {label} } }
}

/// Sleeps for `ms`, then fails with `message`.
#[component]
pub async fn Failing(ms: u64, message: &'static str) -> next::Result<impl View> {
    crate::sleep_ms(ms).await;
    Err::<(), _>(std::io::Error::other(message))?;
    Ok(rsx! { p { "never shown" } })
}
