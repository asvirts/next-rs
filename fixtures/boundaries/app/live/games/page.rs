use next::{NotFound, View, rsx};

use crate::failures::sleep_ms;

/// A page that is still loading when the Shell is sent: it waits 30ms, then
/// finds no such game.
pub async fn page() -> next::Result<impl View> {
    sleep_ms(30).await;
    Err::<(), _>(NotFound)?;
    Ok(rsx! { h1 { "Games" } })
}
