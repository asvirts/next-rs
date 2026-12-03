//! Test utilities for next.rs apps.
//!
//! Add `next-test` as a dev-dependency and drive the whole app through its
//! `tower::Service`, with no server and no port:
//!
//! ```ignore
//! #[next_test::test]
//! async fn home_page_renders() {
//!     let app = next_test::app!();
//!     let res = app.get("/").await;
//!     assert_eq!(res.status(), 200);
//!     assert_eq!(res.html().select("h1").text(), "Hello from next.rs");
//! }
//! ```

#![warn(missing_docs)]

mod html;
mod platform;

use bytes::Bytes;
use http::{HeaderMap, Request, StatusCode};
use http_body_util::BodyExt as _;
use next_server::{App, AppService, IntoPath, Mode};
use tower_service::Service as _;

pub use html::{Document, Selection};
/// Runs an `async fn` test on a current-thread runtime.
pub use next_macros::test;
/// Expands to this crate's app on a fresh Test Platform, as a [`TestApp`].
pub use next_macros::test_app as app;
pub use platform::{TestClock, TestEnv};

/// An app running on a Test Platform. Requests go straight through its
/// Service.
#[derive(Debug, Clone)]
pub struct TestApp {
    service: AppService,
}

impl TestApp {
    /// Runs `app` on a fresh Test Platform. `next_test::app!()` calls this
    /// with the current crate's app.
    pub fn new(app: App) -> Self {
        Self {
            service: app.service(platform::test_platform(), Mode::Test),
        }
    }

    /// Sends a GET for a path or a `Route` and returns the response:
    /// `app.get("/about")` or `app.get(Route::About)`.
    pub async fn get(&self, target: impl IntoPath) -> TestResponse {
        let path = target.into_path();
        let req = Request::get(&path)
            .body(())
            .unwrap_or_else(|e| panic!("invalid path `{path}`: {e}"));
        self.request(req).await
    }

    /// Sends any request through the app's Service and returns the response.
    pub async fn request(&self, req: Request<()>) -> TestResponse {
        let mut service = self.service.clone();
        let res = match service.call(req).await {
            Ok(res) => res,
            Err(never) => match never {},
        };
        let (parts, body) = res.into_parts();
        let body: Bytes = match body.collect().await {
            Ok(collected) => collected.to_bytes(),
            Err(never) => match never {},
        };
        TestResponse {
            status: parts.status,
            headers: parts.headers,
            body,
        }
    }
}

/// A response from a [`TestApp`].
#[derive(Debug, Clone)]
pub struct TestResponse {
    status: StatusCode,
    headers: HeaderMap,
    body: Bytes,
}

impl TestResponse {
    /// The status code.
    pub fn status(&self) -> StatusCode {
        self.status
    }

    /// The headers.
    pub fn headers(&self) -> &HeaderMap {
        &self.headers
    }

    /// The body as text. Panics if it isn't UTF-8.
    pub fn text(&self) -> &str {
        std::str::from_utf8(&self.body).expect("response body is not UTF-8")
    }

    /// The body parsed as an HTML document.
    pub fn html(&self) -> Document {
        Document::parse(self.text())
    }
}

#[doc(hidden)]
pub mod __private {
    use std::future::Future;

    /// Runs a test's future to completion on a current-thread runtime.
    pub fn run<F: Future>(fut: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("couldn't build the test runtime")
            .block_on(fut)
    }
}
