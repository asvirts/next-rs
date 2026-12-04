use next::http::{Response, header};

/// The body back as it came, with the length it had.
pub async fn post(req: next::Request) -> next::Result<Response<Vec<u8>>> {
    let bytes = req.bytes().await?;
    Ok(Response::builder()
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .header("x-length", bytes.len())
        .body(bytes.to_vec())?)
}
