use next::{Metadata, View, rsx};

use crate::components::Outer;

/// A `metadata` export that writes the `theme` cookie and the
/// `accept-language` header into the description.
pub async fn metadata() -> next::Result<Metadata> {
    let theme = crate::cookie_or_none("theme").await?;
    let language = crate::header_or_none("accept-language").await?;
    Ok(Metadata {
        description: Some(format!("{theme} {language}")),
        ..Default::default()
    })
}

/// Shows the `theme` cookie and the `accept-language` header, around a
/// component that reads them too.
pub async fn page() -> next::Result<impl View> {
    let theme = crate::cookie_or_none("theme").await?;
    let language = crate::header_or_none("accept-language").await?;
    Ok(rsx! {
        main {
            p { id: "page-theme", {theme} }
            p { id: "page-language", {language} }
            Outer {}
        }
    })
}
