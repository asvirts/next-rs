//! A response with its own `Set-Cookie`, from a handler that sets another.

use next::http::{Response, header};

pub async fn get() -> next::Result<Response<&'static str>> {
    next::cookies().await?.set(("set", "by-cookies"))?;
    Ok(Response::builder()
        .header(header::SET_COOKIE, "own=by-handler; Path=/api")
        .body("both")
        .unwrap())
}
