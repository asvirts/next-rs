//! Each outcome a handler's `Err` can be.

use super::Params;
use crate::Route;

pub fn get(_req: next::Request, params: Params) -> next::Result<&'static str> {
    match params.kind.as_str() {
        "redirect" => Err(next::redirect(Route::DocsLatest)),
        "permanent" => Err(next::permanent_redirect(Route::DocsLatest)),
        "not_found" => Err(next::not_found()),
        "forbidden" => Err(next::forbidden()),
        "unauthorized" => Err(next::unauthorized()),
        "failure" => Err(next::Error::msg("the feed is down")),
        _ => Ok("fine"),
    }
}
