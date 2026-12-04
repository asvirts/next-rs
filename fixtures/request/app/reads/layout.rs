use next::{Children, View, rsx};

/// Shows the `theme` cookie and the `accept-language` header above the page.
pub async fn layout(children: Children) -> next::Result<impl View> {
    let theme = crate::cookie_or_none("theme").await?;
    let language = crate::header_or_none("accept-language").await?;
    Ok(rsx! {
        header {
            p { id: "layout-theme", {theme} }
            p { id: "layout-language", {language} }
        }
        {children}
    })
}
