//! The request as middleware passed it on, with a header and cookies of its
//! own.

use next::http::Response;

pub async fn get(req: next::Request) -> next::Result<Response<String>> {
    let tag = req.headers().get("x-tag").and_then(|v| v.to_str().ok());
    let flavor = req.cookies().get("flavor").map(|c| c.value());
    let body = format!(
        "tag={} flavor={}",
        tag.unwrap_or("none"),
        flavor.unwrap_or("none")
    );
    let mut cookies = next::cookies().await?;
    cookies.set(("flavor", "vanilla"))?;
    cookies.set(("visited", "yes"))?;
    Ok(Response::builder()
        .header("x-served-by", "handler")
        .body(body)
        .expect("a valid response"))
}
