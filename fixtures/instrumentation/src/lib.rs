//! A fixture app with an `instrumentation.rs`. Its `init` counts its runs,
//! and its `on_request_error` records each failure it's given, for the
//! tests to read by request path. Its pages, Suspense content, `metadata`,
//! route handlers and middleware fail, and some return NotFound or a
//! Redirect, which are not failures.

pub mod components;

next::app!();

use std::future::Future;
use std::pin::Pin;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll};
use std::time::Duration;

use next::instrumentation::{ErrorContext, RouteType};

/// How many times `init` has run in this process.
pub static INIT_RUNS: AtomicUsize = AtomicUsize::new(0);

/// A failure `on_request_error` was given.
#[derive(Debug, Clone)]
pub struct Report {
    /// The path of the request that failed.
    pub path: String,
    /// The error, with its sources.
    pub error: String,
    /// The error's own digest.
    pub error_digest: String,
    /// What `on_request_error` was told about it.
    pub route_path: String,
    pub route_type: RouteType,
    pub digest: String,
}

static REPORTS: Mutex<Vec<Report>> = Mutex::new(Vec::new());

/// Records a failure `on_request_error` was given.
pub fn record(error: &next::Error, req: &next::RequestHead, ctx: &ErrorContext) {
    REPORTS.lock().unwrap().push(Report {
        path: req.path().to_owned(),
        error: format!("{error:#}"),
        error_digest: error.digest(),
        route_path: ctx.route_path.clone(),
        route_type: ctx.route_type,
        digest: ctx.digest.clone(),
    });
}

/// The failures `on_request_error` was given for requests to `path`.
pub fn reports_for(path: &str) -> Vec<Report> {
    REPORTS
        .lock()
        .unwrap()
        .iter()
        .filter(|report| report.path == path)
        .cloned()
        .collect()
}

/// Sleeps for `ms` milliseconds on the Platform Clock.
pub async fn sleep_ms(ms: u64) {
    next::platform()
        .expect("components render inside a request")
        .clock()
        .sleep(Duration::from_millis(ms))
        .await;
}

/// Lets other work run once, as a call to an error tracker would.
pub fn yield_now() -> impl Future<Output = ()> + Send {
    struct YieldNow(bool);

    impl Future for YieldNow {
        type Output = ();

        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
            if self.0 {
                return Poll::Ready(());
            }
            self.0 = true;
            cx.waker().wake_by_ref();
            Poll::Pending
        }
    }

    YieldNow(false)
}

/// Counts a run of `init`.
pub fn count_init() {
    INIT_RUNS.fetch_add(1, Ordering::SeqCst);
}
