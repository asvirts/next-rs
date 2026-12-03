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

use std::any::Any;
use std::fmt;
use std::future::Future;

use bytes::Bytes;
use http::{HeaderMap, Request, StatusCode};
use http_body_util::BodyExt as _;
use next_server::{App, AppService, Clock, Env, Files, IntoPath, Mode, Platform, PlatformBuilder};
use tower_service::Service as _;

pub use html::{Document, Selection};
/// Runs an `async fn` test on a current-thread runtime with a fresh Test
/// Platform installed, so `next::platform()` works in the test body.
pub use next_macros::test;
/// Expands to this crate's app on a fresh Test Platform, as a [`TestApp`],
/// serving the files in the crate's `public/` folder.
/// `app!(builder)` runs it on the Platform a [`TestAppBuilder`] describes
/// instead: `next_test::app!(TestApp::builder().clock(my_clock))`.
pub use next_macros::test_app as app;
pub use platform::{FolderFiles, TestClock, TestEnv, test_platform};

/// An app running on a Test Platform. Requests go straight through its
/// Service.
#[derive(Debug, Clone)]
pub struct TestApp {
    service: AppService,
    /// The Clock the app reads, when it's a [`TestClock`].
    clock: Option<TestClock>,
}

impl TestApp {
    /// Runs `app` on a fresh Test Platform with no files. `next_test::app!()`
    /// does the same for the current crate's app, and serves its `public/`
    /// folder too.
    // Hidden: not part of the milestone's API (`next_test::app!()` is how an
    // app gets its TestApp), and nothing uses it yet.
    #[doc(hidden)]
    pub fn new(app: App) -> Self {
        Self::builder().build(app)
    }

    /// Starts a Test Platform whose slots can be swapped one at a time. Pass
    /// it to `next_test::app!(..)` to run the app on it.
    pub fn builder() -> TestAppBuilder {
        let clock = TestClock::new();
        TestAppBuilder {
            platform: test_platform().clock(clock.clone()),
            clock: Some(clock),
            files_swapped: false,
        }
    }

    /// The app's Clock. It stands still until [`TestClock::advance`] moves it.
    ///
    /// Panics if [`TestAppBuilder::clock`] swapped in a Clock that isn't a
    /// [`TestClock`]; move that Clock through your own handle instead.
    pub fn clock(&self) -> &TestClock {
        self.clock.as_ref().expect(
            "this app's Clock isn't a TestClock: TestApp::builder().clock(..) swapped it, \
             so move it through your own handle",
        )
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
    // Hidden: `request` is out of scope for this milestone (it arrives with
    // `post_form` and friends). The fixtures use it for their HEAD and 405
    // tests until the spec adds it.
    #[doc(hidden)]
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

/// A Test Platform under construction, for [`TestApp::builder`]. Each slot
/// starts as the Test Platform's and can be swapped on its own.
pub struct TestAppBuilder {
    platform: PlatformBuilder,
    /// The Clock in the Platform, when it's a [`TestClock`].
    clock: Option<TestClock>,
    /// Whether [`TestAppBuilder::files`] replaced the app's `public/` files.
    files_swapped: bool,
}

impl TestAppBuilder {
    /// Swaps the Clock. If `clock` is a [`TestClock`], [`TestApp::clock`]
    /// returns it.
    pub fn clock(mut self, clock: impl Clock) -> Self {
        let test_clock = (&clock as &dyn Any).downcast_ref::<TestClock>().cloned();
        self.platform = self.platform.clock(clock);
        self.clock = test_clock;
        self
    }

    /// Swaps the Files Capability. `next_test::app!(..)` otherwise serves the
    /// app's `public/` folder.
    pub fn files(mut self, files: impl Files) -> Self {
        self.platform = self.platform.files(files);
        self.files_swapped = true;
        self
    }

    /// Swaps the Env.
    pub fn env(mut self, env: impl Env) -> Self {
        self.platform = self.platform.env(env);
        self
    }

    /// Runs `app` on this Platform. Unless [`TestAppBuilder::files`] swapped
    /// them, it has no files: `next_test::app!(builder)` gives the app its
    /// `public/` folder as well.
    pub fn build(self, app: App) -> TestApp {
        TestApp {
            service: app.service(self.platform.build(), Mode::Test),
            clock: self.clock,
        }
    }
}

impl fmt::Debug for TestAppBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TestAppBuilder").finish_non_exhaustive()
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

    /// The body's bytes.
    // Hidden: not in the milestone's `TestResponse` API. The `public`
    // fixture uses it for a file that isn't text until the spec adds it.
    #[doc(hidden)]
    pub fn bytes(&self) -> &[u8] {
        &self.body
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

/// Runs `fut` with `platform` installed ambiently, so that `next::platform()`
/// and the functions built on it return `platform` while `fut` runs, as they
/// would inside a request.
pub fn with_platform<F: Future>(platform: Platform, fut: F) -> impl Future<Output = F::Output> {
    next_server::with_platform(platform, Mode::Test, fut)
}

#[doc(hidden)]
pub mod __private {
    use std::future::Future;

    use next_server::App;

    use crate::{FolderFiles, TestApp, TestAppBuilder};

    /// What `next_test::app!(..)` expands to: `app` on `builder`'s Platform,
    /// serving the `public/` folder of the crate in `manifest_dir` unless the
    /// builder swapped the Files.
    pub fn app(builder: TestAppBuilder, app: App, manifest_dir: &str) -> TestApp {
        let builder = if builder.files_swapped {
            builder
        } else {
            builder.files(FolderFiles::new(
                std::path::Path::new(manifest_dir).join("public"),
            ))
        };
        builder.build(app)
    }

    /// Runs a test's future to completion on a current-thread runtime, with a
    /// fresh Test Platform installed.
    pub fn run<F: Future>(fut: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("couldn't build the test runtime")
            .block_on(crate::with_platform(crate::test_platform().build(), fut))
    }
}
