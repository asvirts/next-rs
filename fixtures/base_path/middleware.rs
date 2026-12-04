//! Guards the dashboard. `MATCHER` and `req.path()` are below `base_path`.

use next::http::Response;
use next::{Middleware, RequestHead};

use crate::Route;

pub const MATCHER: &[&str] = &["/dashboard/:path*"];

pub fn middleware(req: RequestHead) -> Middleware {
    if req.path() == "/dashboard/whoami" {
        let body = format!("path {} uri {}", req.path(), req.uri());
        return Middleware::respond(Response::new(body));
    }
    if req.path() == "/dashboard/team" {
        return Middleware::rewrite(Route::About);
    }
    if req.cookies().has("session") {
        Middleware::next()
    } else {
        Middleware::redirect(Route::Login)
    }
}
