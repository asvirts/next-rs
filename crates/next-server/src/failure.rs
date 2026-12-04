//! What happens to a failure: it's logged once, with its digest, and given
//! to the app's `on_request_error`; a render's gets the built-in 500, with
//! the full message in dev and tests and only a digest in production
//! (ADR-0006).

use std::sync::{Arc, Mutex};

use http::Response;
use next_view::{Error, Html};

use crate::instrumentation::{ErrorContext, RouteType};
use crate::{Body, Mode, context, responses};

/// Logs `error`, which failed a render that no Error boundary caught, gives
/// it to the app's `on_request_error`, and returns the built-in 500 document
/// for it. It's standalone rather than wrapped in the app's layouts, so it
/// works even when a layout is what failed.
pub(crate) async fn server_error(error: Error, mode: Mode) -> Html {
    let (error, digest) = report(error, RouteType::Render, "a page failed to render").await;
    server_error_document(&error, &digest, mode)
}

/// The built-in 500 document for `error`, logged already with `digest`.
pub(crate) fn server_error_document(error: &Error, digest: &str, mode: Mode) -> Html {
    match mode {
        Mode::Production => responses::server_error_with_digest(digest),
        Mode::Development | Mode::Test => {
            responses::server_error_with_message(&format!("{error:?}"))
        }
    }
}

/// Logs `error` through `tracing` next to its digest, then gives it to the
/// app's `on_request_error`, if it has one, as a failure in a `route_type`.
/// Once that has returned, it gives the error back, with its digest.
pub(crate) async fn report(error: Error, route_type: RouteType, message: &str) -> (Error, String) {
    let digest = log(&error, message);
    tell_app(&error, route_type).await;
    (error, digest)
}

/// Logs `error` through `tracing` next to its digest, and returns the digest.
pub(crate) fn log(error: &Error, message: &str) -> String {
    let digest = error.digest();
    // The whole chain, as `{error:#}` writes it outside production: the log
    // always has the full error.
    let full = error
        .chain()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(": ");
    tracing::error!(digest = %digest, error = %full, "{message}");
    digest
}

/// Whether a failure in the current request goes to an `on_request_error`.
pub(crate) fn app_hears() -> bool {
    context::current().is_some_and(|ctx| ctx.on_request_error.is_some() && ctx.request.is_some())
}

/// Gives `error`, which is logged already, to the app's `on_request_error`,
/// if it has one, as a failure in a `route_type`, and runs it to completion
/// inside the request: nothing is spawned.
pub(crate) async fn tell_app(error: &Error, route_type: RouteType) {
    let Some(ctx) = context::current() else {
        return;
    };
    let (Some(on_request_error), Some(head)) = (ctx.on_request_error, &ctx.request) else {
        return;
    };
    let error_ctx = ErrorContext {
        route_path: ctx.route.to_owned(),
        route_type,
        digest: error.digest(),
    };
    if let Some(report) = on_request_error(error, head, &error_ctx) {
        report.await;
    }
}

/// A failure that made a response, logged already, which the app's
/// `on_request_error` is still to be given: a response's own conversion
/// can't wait for it, so whoever sends the response does.
#[derive(Clone)]
struct Unreported(Arc<Mutex<Option<Error>>>);

/// Marks `res`, the response `error` made, as not yet given to the app's
/// `on_request_error`.
pub(crate) fn mark_unreported(res: &mut Response<Body>, error: Error) {
    res.extensions_mut()
        .insert(Unreported(Arc::new(Mutex::new(Some(error)))));
}

/// The failure `res` was made from that the app's `on_request_error` is
/// still to be given, if there is one.
pub(crate) fn take_unreported(res: &mut Response<Body>) -> Option<Error> {
    let unreported = res.extensions_mut().remove::<Unreported>()?;
    unreported
        .0
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
}

/// Logs `error`, which an Error boundary caught, through `tracing` next to
/// its digest: what its error.rs shows as `{error}` in production.
pub(crate) fn caught(error: &Error) {
    log(error, "an Error boundary caught a failure");
}
