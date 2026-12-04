//! A fixture app with a `middleware.rs` and no `MATCHER`, so it runs on
//! every request but `public/` files and `/_next/…`: each of its four
//! outcomes, the errors it can return, what it can reach, `req.kind()`, and
//! the headers and cookies it passes on.

use std::time::Duration;

use next::{View, component, rsx};

next::app!();

/// Renders after the Shell has gone, once the Platform Clock has moved
/// 10ms, showing the `x-tag` header it reads then.
#[component]
pub async fn Later() -> next::Result<impl View> {
    next::platform()?
        .clock()
        .sleep(Duration::from_millis(10))
        .await;
    let headers = next::headers().await?;
    let tag = headers
        .get("x-tag")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("none")
        .to_owned();
    Ok(rsx! { p { class: "later", "later: {tag}" } })
}
