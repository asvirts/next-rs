//! Sets one cookie twice and another once, then deletes the first.

pub async fn get() -> next::Result<&'static str> {
    let mut cookies = next::cookies().await?;
    cookies.set(("theme", "dark"))?;
    cookies.set(("lang", "en"))?;
    cookies.set(("theme", "light"))?;
    cookies.delete("theme")?;
    Ok("done")
}
