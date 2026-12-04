use next::{View, rsx};

/// The request as middleware passed it on: its `x-tag` header, its `flavor`
/// cookie and its whole `Cookie` header.
pub async fn page() -> next::Result<impl View> {
    let headers = next::headers().await?;
    let header = |name: &str| {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("none")
            .to_owned()
    };
    let (tag, cookie_header) = (header("x-tag"), header("cookie"));
    let cookies = next::cookies().await?;
    let flavor = cookies.get("flavor").map_or("none", |c| c.value()).to_owned();
    Ok(rsx! {
        h1 { "Tagged" }
        p { id: "tag", "{tag}" }
        p { id: "flavor", "{flavor}" }
        p { id: "cookie-header", "{cookie_header}" }
    })
}
