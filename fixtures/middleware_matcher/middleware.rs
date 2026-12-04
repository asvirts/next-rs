//! Sends visitors without a session to the login page, and hands the user a
//! session signs in on to the dashboard: sync and infallible, on the
//! dashboard only.

use next::{Middleware, RequestHead};

use crate::{Route, User};

pub const MATCHER: &[&str] = &["/dashboard/:path*"];

pub fn middleware(req: RequestHead) -> Middleware {
    match req.cookies().get("session") {
        Some(session) => Middleware::next().with(User {
            name: session.value().to_owned(),
        }),
        None => Middleware::redirect(Route::Login),
    }
}
