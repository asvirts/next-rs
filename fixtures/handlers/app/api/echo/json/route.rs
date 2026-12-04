use next::Json;

use crate::Item;

pub async fn post(req: next::Request) -> next::Result<Json<Item>> {
    let mut item: Item = req.json().await?;
    item.count += 1;
    Ok(Json(item))
}
