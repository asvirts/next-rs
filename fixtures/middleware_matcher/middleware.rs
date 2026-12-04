//! Sends visitors without a session to the login page: sync and
//! infallible, on the dashboard only.

use next::{Middleware, RequestHead};

use crate::Route;

pub const MATCHER: &[&str] = &["/dashboard/:path*"];

pub fn middleware(req: RequestHead) -> Middleware {
    if req.cookies().has("session") {
        Middleware::next()
    } else {
        Middleware::redirect(Route::Login)
    }
}
