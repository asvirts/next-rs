pub async fn post(req: next::Request) -> next::Result<String> {
    let text = req.text().await?;
    Ok(format!("text: {text}"))
}
