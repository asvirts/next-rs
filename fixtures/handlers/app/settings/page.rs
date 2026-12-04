use next::{View, rsx};

/// Tries to set a cookie while rendering, which only a route handler may do.
pub async fn page() -> next::Result<impl View> {
    next::cookies().await?.set(("theme", "dark"))?;
    Ok(rsx! { main { "saved" } })
}
