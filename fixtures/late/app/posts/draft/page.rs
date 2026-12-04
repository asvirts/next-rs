use next::{View, rsx};

/// A slow page under its Segment's loading state: after 50ms it finds no
/// such post.
pub async fn page() -> next::Result<impl View> {
    crate::sleep_ms(50).await;
    Err::<(), _>(next::not_found())?;
    Ok(rsx! { h1 { "Draft" } })
}
