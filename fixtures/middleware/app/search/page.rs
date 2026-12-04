use next::{View, rsx};

/// The query it was rendered for, as `search_params()` reads it.
pub async fn page() -> next::Result<impl View> {
    let query = next::search_params().await?;
    let q = query.get("q").unwrap_or("").to_owned();
    let page = query.get("page").unwrap_or("").to_owned();
    let all = query.to_string();
    Ok(rsx! {
        h1 { "Search" }
        p { id: "q", "{q}" }
        p { id: "page", "{page}" }
        p { id: "query", "{all}" }
    })
}
