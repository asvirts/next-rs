use next::{View, rsx};

/// Shows the decoded `q`, or says there is none.
pub async fn page() -> next::Result<impl View> {
    let query = next::search_params().await?;
    let q = query.get("q").map(str::to_owned);
    Ok(rsx! {
        main {
            match q {
                Some(q) => rsx! { p { id: "q", {q} } },
                None => rsx! { p { id: "none", "No query" } },
            }
            p { id: "query", {query.to_string()} }
        }
    })
}
