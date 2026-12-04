//! The app's middleware: async and fallible, deciding by path.

use next::http::{Response, StatusCode};
use next::{Href, Middleware, RequestHead};

use crate::Route;

/// What went wrong in `/outcome/failure`.
#[derive(Debug)]
pub struct Broken;

impl std::fmt::Display for Broken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the middleware broke")
    }
}

impl std::error::Error for Broken {}

pub async fn middleware(req: RequestHead) -> next::Result<Middleware> {
    // Any request can ask what kind it is.
    if req.headers().contains_key("x-show-kind") {
        return Ok(Middleware::respond(Response::new(format!(
            "{:?}",
            req.kind()
        ))));
    }
    Ok(match req.path() {
        // Never reached: `public/` files and framework paths skip middleware.
        "/robots.txt" | "/_next/dev/client.js" => {
            Middleware::respond(Response::new("middleware saw it"))
        }
        "/respond" => Middleware::respond(
            Response::builder()
                .status(StatusCode::ACCEPTED)
                .header("x-answered-by", "middleware")
                .body("answered by middleware")
                .expect("a valid response"),
        ),
        "/redirect" => Middleware::redirect(Route::About),
        "/redirect/permanent" => Middleware::redirect(Route::About).permanent(),
        "/redirect/external" => Middleware::redirect("https://example.com/elsewhere"),
        "/rewrite" => {
            Middleware::rewrite(Href::from(Route::Search).query([("q", "rust"), ("page", "1")]))
        }
        "/old-about" => Middleware::rewrite(Route::About),
        "/rewrite/whoami" => Middleware::rewrite("/api/whoami"),
        "/rewrite/cookie" => Middleware::rewrite("/api/cookie"),
        "/rewrite/external" => Middleware::rewrite("https://example.com/"),
        "/tagged" | "/tagged/streamed" | "/api/tagged" => tagged(Middleware::next()),
        "/tagged/rewrite" => tagged(Middleware::rewrite("/api/tagged")),
        "/tagged/redirect" => tagged(Middleware::redirect(Route::About)),
        "/tagged/invalid" => Middleware::next().response_header("x-bad", "a\nb"),
        "/outcome/not_found" | "/missing/not_found" => return Err(next::not_found()),
        "/outcome/forbidden" | "/api/guarded" => return Err(next::forbidden()),
        "/outcome/unauthorized" => return Err(next::unauthorized()),
        "/outcome/redirect" => return Err(next::redirect(Route::About)),
        "/outcome/failure" => return Err(Broken.into()),
        "/reach" => {
            // It runs inside the request: the Platform and request reads work.
            let greeting = next::env("GREETING")?.unwrap_or_else(|| "unset".into());
            let cookies = next::cookies().await?;
            let flavor = cookies.get("flavor").map_or("none", |c| c.value());
            Middleware::respond(Response::new(format!("{greeting}, {flavor}")))
        }
        _ => Middleware::next(),
    })
}

/// `outcome`, passing on a request header, response headers and a cookie.
fn tagged(outcome: Middleware) -> Middleware {
    outcome
        .request_header("x-tag", "from-middleware")
        .response_header("x-middleware", "yes")
        .response_header("x-served-by", "middleware")
        .cookie(("flavor", "mint"))
}
