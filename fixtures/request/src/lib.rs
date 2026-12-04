//! A fixture app whose pages read the request they answer.

pub mod components;

next::app!();

use next::NoRequestContext;

/// The request's cookie `name`, or `none`.
pub async fn cookie_or_none(name: &str) -> Result<String, NoRequestContext> {
    Ok(next::cookies()
        .await?
        .get(name)
        .map_or("none".to_owned(), |cookie| cookie.value().to_owned()))
}

/// The request's header `name`, or `none`.
pub async fn header_or_none(name: &str) -> Result<String, NoRequestContext> {
    Ok(next::headers()
        .await?
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map_or("none".to_owned(), str::to_owned))
}
