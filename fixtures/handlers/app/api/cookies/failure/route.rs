//! Sets a cookie, then fails.

pub async fn get() -> next::Result<&'static str> {
    next::cookies().await?.set(("half", "done"))?;
    Err(next::Error::msg("the store is down"))
}
