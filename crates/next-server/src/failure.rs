//! What happens to an error a render failed with: the built-in 500, with the
//! full message in dev and tests and only a digest in production (ADR-0006).

use next_view::{Error, Html};

use crate::{Mode, responses};

/// Logs `error` through `tracing` next to its digest, and returns the
/// built-in 500 document for it. It's standalone rather than wrapped in the
/// app's layouts, so it works even when a layout is what failed.
pub(crate) fn server_error(error: &Error, mode: Mode) -> Html {
    let digest = log(error, "a page failed to render");
    server_error_document(error, &digest, mode)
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
