use crate::Item;

pub async fn post(req: next::Request) -> next::Result<String> {
    let item: Item = req.form().await?;
    Ok(format!("{} x{}", item.id, item.count))
}
