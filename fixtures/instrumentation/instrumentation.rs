//! The app's instrumentation: an async, fallible `init`, which needs the
//! Platform, and an async `on_request_error`.

use next::instrumentation::ErrorContext;
use next::{Error, RequestHead};

/// Runs once per test process, with the Platform installed: reading the
/// Env would fail without it.
pub async fn init() -> next::Result<()> {
    next::env("HOME")?;
    crate::count_init();
    Ok(())
}

/// Records each failure once it has yielded, as a call to an error tracker
/// would, so a failure is recorded only if it runs to completion.
pub async fn on_request_error(error: &Error, req: &RequestHead, ctx: &ErrorContext) {
    crate::yield_now().await;
    crate::record(error, req, ctx);
}
