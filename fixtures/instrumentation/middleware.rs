//! Middleware that fails when the request has an `x-fail` header, and
//! otherwise lets it through.

use next::{Middleware, RequestHead};

pub fn middleware(req: RequestHead) -> next::Result<Middleware> {
    if req.headers().contains_key("x-fail") {
        return Err(next::Error::msg("the middleware failed"));
    }
    Ok(Middleware::next())
}
