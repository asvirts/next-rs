//! A logout: deletes the session cookie, which later reads no longer see.

pub async fn post() -> next::Result<String> {
    next::cookies().await?.delete("session")?;
    Ok(format!("{}", next::cookies().await?.has("session")))
}
