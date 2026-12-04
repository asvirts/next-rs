//! An async Server component that fails after a while.

use next::{View, component, rsx};

/// Sleeps for `ms`, then fails: its sensor reading doesn't parse.
#[component]
pub async fn Gauge(ms: u64) -> next::Result<impl View> {
    crate::sleep_ms(ms).await;
    let value: u32 = "offline".parse()?;
    Ok(rsx! { meter { value: value } })
}
