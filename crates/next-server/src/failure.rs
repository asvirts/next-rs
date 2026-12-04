//! What happens to an error a render failed with: the built-in 500, with the
//! full message in dev and tests and only a digest in production (ADR-0006).

use next_view::{Error, Html};

use crate::outcome::{self, Outcome};
use crate::{Mode, responses};

/// Logs `error` through `tracing` next to its digest, and returns the
/// built-in 500 document for it. It's standalone rather than wrapped in the
/// app's layouts, so it works even when a layout is what failed.
pub(crate) fn server_error(error: &Error, mode: Mode) -> Html {
    let digest = log(error, "a page failed to render");
    match mode {
        Mode::Production => responses::server_error_with_digest(&digest),
        Mode::Development | Mode::Test => {
            responses::server_error_with_message(&format!("{error:?}"))
        }
    }
}

/// Logs `error` through `tracing` next to its digest, and returns the digest.
fn log(error: &Error, message: &str) -> String {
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

/// Logs `error`, which an Error boundary caught, through `tracing` next to
/// its digest: what its error.rs shows as `{error}` in production.
pub(crate) fn caught(error: &Error) {
    log(error, "an Error boundary caught a failure");
}

/// Logs `error`, which no Error boundary caught and global_error.rs is about
/// to render, through `tracing` next to its digest.
pub(crate) fn caught_by_global_error(error: &Error) {
    log(error, "global_error.rs caught a failure");
}

/// Logs an error a Suspense boundary's content failed with after the Shell
/// was sent, when the status could no longer change. The boundary keeps its
/// fallback.
//
// An interim: an Error boundary inside the content catches its failures
// before it's sent, but an outcome that reaches the boundary's own region
// after the commit is handled in the browser later (#75).
pub(crate) fn boundary_failed(error: Error) {
    match outcome::of(error) {
        Outcome::NotFound => {
            tracing::warn!("a Suspense boundary returned NotFound after the Shell was sent")
        }
        Outcome::Forbidden => {
            tracing::warn!("a Suspense boundary returned Forbidden after the Shell was sent")
        }
        Outcome::Unauthorized => {
            tracing::warn!("a Suspense boundary returned Unauthorized after the Shell was sent")
        }
        Outcome::Redirect(target) => tracing::warn!(
            to = %target.location(),
            "a Suspense boundary returned a Redirect after the Shell was sent"
        ),
        Outcome::Failure(error) => {
            log(
                &error,
                "a Suspense boundary failed after the Shell was sent",
            );
        }
    }
}
