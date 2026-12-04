//! A login: sets a session cookie, then reads it back in the same request,
//! through the same handle and through a new `next::cookies()`.

use next::Cookie;
use next::cookie::SameSite;

pub async fn post() -> next::Result<String> {
    let mut cookies = next::cookies().await?;
    let before = cookies
        .get("session")
        .map_or("none".to_owned(), |c| c.value().to_owned());
    cookies.set(
        Cookie::build(("session", "new token"))
            .http_only(true)
            .secure(true)
            .same_site(SameSite::Lax)
            .max_age(next::cookie::time::Duration::hours(1)),
    )?;
    let same = cookies.get("session").map(|c| c.value().to_owned());
    let later = next::cookies().await?;
    let later = later.get("session").map(|c| c.value().to_owned());
    Ok(format!("{before} -> {same:?} {later:?}"))
}
