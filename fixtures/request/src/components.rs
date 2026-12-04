//! Components that read the request.

use next::{View, component, rsx};

/// A sync component around an async one that reads the request.
#[component]
pub fn Outer() -> impl View {
    rsx! { section { Inner {} } }
}

/// Awaits `connection()`, then shows the `theme` cookie and the
/// `accept-language` header.
#[component]
pub async fn Inner() -> next::Result<impl View> {
    next::connection().await?;
    let theme = crate::cookie_or_none("theme").await?;
    let language = crate::header_or_none("accept-language").await?;
    Ok(rsx! {
        p { id: "component-theme", {theme} }
        p { id: "component-language", {language} }
    })
}
