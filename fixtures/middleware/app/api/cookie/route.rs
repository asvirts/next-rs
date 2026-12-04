//! Sets a cookie, as a route handler may.

pub async fn get() -> next::Result<&'static str> {
    next::cookies().await?.set(("visited", "yes"))?;
    Ok("cookie set")
}
