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
//!
//! [`request`] builds any other request, with headers, cookies and a body:
//!
//! ```ignore
//! let req = next_test::request::get("/").cookie("theme", "dark").build();
//! let res = app.request(req).await;
//! ```
//!
//! [`render`] renders one component, or any view, on its own:
//!
//! ```ignore
//! let doc = next_test::render(rsx! { Card { title: "x" } }).await;
//! assert_eq!(doc.select("h2").text(), "x");
//! ```

#![warn(missing_docs)]

mod html;
mod platform;
mod render;
pub mod request;

use std::any::Any;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::OnceLock;
use std::task::{Context, Poll};

use bytes::Bytes;
use http::header::SET_COOKIE;
use http::{HeaderMap, Request, StatusCode};
use http_body::Body as _;
use next_server::{
    App, AppService, Clock, Cookie, Env, Files, IntoPath, Mode, Platform, PlatformBuilder,
};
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
pub use render::render;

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

    /// Sends any request through the app's Service and returns the response,
    /// once its whole body has arrived. [`request::get`] and the other
    /// methods' fns build one:
    /// `app.request(next_test::request::get("/").cookie("theme", "dark").build())`.
    ///
    /// Its body is anything that converts into a `next::Body`: bytes, a
    /// string, `()`, or a `next::Body` itself, such as one that streams.
    pub async fn request<B: Into<next_server::Body>>(&self, req: Request<B>) -> TestResponse {
        let mut res = self.open(req).await;
        let mut frames = Vec::new();
        while let Some(frame) = res.frame().await {
            frames.push(frame);
        }
        TestResponse::new(res.status, res.headers, frames)
    }

    /// Sends a request through the app's Service and returns the response as
    /// soon as its head is ready, with its body still to come frame by frame.
    // Hidden: for tests that watch a page stream, frame by frame.
    #[doc(hidden)]
    pub async fn open<B: Into<next_server::Body>>(&self, req: Request<B>) -> StreamingResponse {
        let mut service = self.service.clone();
        let res = match service.call(req.map(Into::into)).await {
            Ok(res) => res,
            Err(never) => match never {},
        };
        let (parts, body) = res.into_parts();
        StreamingResponse {
            status: parts.status,
            headers: parts.headers,
            body,
        }
    }
}

/// A response whose head has arrived and whose body comes frame by frame.
#[doc(hidden)]
#[derive(Debug)]
pub struct StreamingResponse {
    status: StatusCode,
    headers: HeaderMap,
    body: next_server::Body,
}

impl StreamingResponse {
    /// The status code.
    pub fn status(&self) -> StatusCode {
        self.status
    }

    /// The headers.
    pub fn headers(&self) -> &HeaderMap {
        &self.headers
    }

    /// Polls for the body's next frame: `None` once it has ended.
    pub fn poll_frame(&mut self, cx: &mut Context<'_>) -> Poll<Option<Bytes>> {
        loop {
            let frame = match std::task::ready!(Pin::new(&mut self.body).poll_frame(cx)) {
                None => return Poll::Ready(None),
                Some(Ok(frame)) => frame,
                Some(Err(never)) => match never {},
            };
            if let Ok(data) = frame.into_data() {
                return Poll::Ready(Some(data));
            }
        }
    }

    /// The body's next frame: `None` once it has ended.
    pub async fn frame(&mut self) -> Option<Bytes> {
        std::future::poll_fn(|cx| self.poll_frame(cx)).await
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
    ///
    /// The first app built in a test process runs the `init` of the app's
    /// `instrumentation.rs` on this Platform, since a global `tracing`
    /// subscriber can only be installed once. If it fails, building this
    /// app and every later one panics with its error.
    pub fn build(self, app: App) -> TestApp {
        let platform = self.platform.build();
        init_once(&app, &platform);
        TestApp {
            service: app.service(platform, Mode::Test),
            clock: self.clock,
        }
    }
}

/// Runs `app`'s `init` on `platform`, if this test process hasn't run it
/// yet, and panics if it failed, now or the first time.
fn init_once(app: &App, platform: &Platform) {
    static INIT: OnceLock<Result<(), String>> = OnceLock::new();
    if !app.has_instrumentation() {
        return;
    }
    let result = INIT.get_or_init(|| {
        let (app, platform) = (app.clone(), platform.clone());
        // On a thread of its own, since a test may already be inside a
        // runtime, and `init` may not be `Send`.
        std::thread::spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("couldn't build a runtime for instrumentation.rs's `init`")
                .block_on(app.init(platform, Mode::Test))
                .map_err(|e| format!("{e:#}"))
        })
        .join()
        .unwrap_or_else(|_| Err("it panicked".to_owned()))
    });
    if let Err(e) = result {
        panic!("instrumentation.rs's `init` failed: {e}");
    }
}

impl fmt::Debug for TestAppBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TestAppBuilder").finish_non_exhaustive()
    }
}

/// A response from a [`TestApp`].
///
/// A page that streamed arrives as its Shell, then each Suspense boundary's
/// content and each Late outcome. [`text`](TestResponse::text) and
/// [`html`](TestResponse::html) are the document a browser ends up with once
/// every chunk is applied; [`shell`](TestResponse::shell) is what arrived
/// first.
#[derive(Debug, Clone)]
pub struct TestResponse {
    status: StatusCode,
    headers: HeaderMap,
    /// The body as sent.
    body: Bytes,
    /// How much of `body` the first frame was.
    shell_len: usize,
    /// The final document, when the body is UTF-8.
    document: Option<String>,
}

impl TestResponse {
    fn new(status: StatusCode, headers: HeaderMap, frames: Vec<Bytes>) -> Self {
        let shell_len = frames.first().map_or(0, Bytes::len);
        let body: Bytes = if frames.len() == 1 {
            frames.into_iter().next().unwrap()
        } else {
            frames.concat().into()
        };
        let document = std::str::from_utf8(&body).ok().map(|sent| {
            if shell_len == body.len() {
                sent.to_owned()
            } else {
                next_view::stream::final_document(sent)
            }
        });
        Self {
            status,
            headers,
            body,
            shell_len,
            document,
        }
    }

    /// The status code.
    pub fn status(&self) -> StatusCode {
        self.status
    }

    /// The headers.
    pub fn headers(&self) -> &HeaderMap {
        &self.headers
    }

    /// The cookies the response sets, parsed from its `Set-Cookie` headers
    /// in order, with their attributes: `res.cookies()[0].http_only()`. A
    /// deleted cookie is one with an empty value that has already expired.
    /// Panics if a `Set-Cookie` header isn't a cookie.
    pub fn cookies(&self) -> Vec<Cookie<'static>> {
        self.headers
            .get_all(SET_COOKIE)
            .iter()
            .map(|value| {
                let text = value
                    .to_str()
                    .unwrap_or_else(|_| panic!("a Set-Cookie header isn't text: {value:?}"));
                Cookie::parse_encoded(text.to_owned())
                    .unwrap_or_else(|e| panic!("`Set-Cookie: {text}` isn't a cookie: {e}"))
            })
            .collect()
    }

    /// The body's bytes, as sent.
    // Hidden: not in the milestone's `TestResponse` API. The `public`
    // fixture uses it for a file that isn't text until the spec adds it.
    #[doc(hidden)]
    pub fn bytes(&self) -> &[u8] {
        &self.body
    }

    /// The final document as text: for a page that streamed, with each
    /// Suspense boundary's content in place of its fallback, and each Late
    /// outcome's page in place of the region or body it replaced. A late
    /// Redirect's meta refresh and script are left at the end of the body,
    /// as a browser has them until it leaves. Panics if the body isn't
    /// UTF-8.
    pub fn text(&self) -> &str {
        self.document
            .as_deref()
            .expect("response body is not UTF-8")
    }

    /// The final document, parsed.
    pub fn html(&self) -> Document {
        Document::parse(self.text())
    }

    /// The Shell: the first part of the body that arrived, with the fallbacks
    /// of the Suspense boundaries that hadn't finished. A response that
    /// didn't stream is all Shell.
    pub fn shell(&self) -> Shell {
        let text = std::str::from_utf8(&self.body[..self.shell_len])
            .expect("response body is not UTF-8")
            .to_owned();
        Shell { text }
    }
}

/// The part of a page that arrived first, from [`TestResponse::shell`].
#[derive(Debug, Clone)]
pub struct Shell {
    text: String,
}

impl Shell {
    /// The Shell's markup.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The Shell, parsed as a document.
    pub fn html(&self) -> Document {
        Document::parse(&self.text)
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
