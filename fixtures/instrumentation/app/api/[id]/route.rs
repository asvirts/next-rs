//! A route handler that fails.

use super::Params;

pub async fn get(_req: next::Request, params: Params) -> next::Result<String> {
    Err(next::Error::msg(format!("item {} failed to load", params.id)))
}
