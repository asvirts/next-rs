//! `fn(req, params)`, sync and async, fallible and not.

use next::Json;
use next::http::StatusCode;

use super::Params;
use crate::Item;

/// Async and fallible: an item, or NotFound for `missing`.
pub async fn get(_req: next::Request, params: Params) -> next::Result<Json<Item>> {
    if params.id == "missing" {
        return Err(next::not_found());
    }
    Ok(Json(Item {
        id: params.id,
        count: 1,
    }))
}

/// Async and infallible: the posted item, stored under this id.
pub async fn put(req: next::Request, params: Params) -> (StatusCode, Json<Item>) {
    let count = req.json::<Item>().await.map_or(0, |item| item.count);
    (
        StatusCode::CREATED,
        Json(Item {
            id: params.id,
            count,
        }),
    )
}

/// Sync and fallible.
pub fn patch(_req: next::Request, params: Params) -> next::Result<String> {
    Ok(format!("patched {}", params.id))
}
