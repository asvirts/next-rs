//! What happens to an error a render failed with: the built-in 500, with the
//! full message in dev and tests and only a digest in production (ADR-0006).

use std::hash::{BuildHasher as _, Hash as _, Hasher as _, RandomState};
use std::sync::OnceLock;

use next_view::{Error, Html};

use crate::{Mode, responses};

/// Logs `error` through `tracing` next to its digest, and returns the
/// built-in 500 document for it. It's standalone rather than wrapped in the
/// app's layouts, so it works even when a layout is what failed.
pub(crate) fn server_error(error: &Error, mode: Mode) -> Html {
    let digest = digest(error);
    tracing::error!(digest = %digest, error = %format_args!("{error:#}"), "a page failed to render");
    match mode {
        Mode::Production => responses::server_error_with_digest(&digest),
        Mode::Development | Mode::Test => {
            responses::server_error_with_message(&format!("{error:?}"))
        }
    }
}

/// A short code that ties the 500 a visitor sees to the full error in the
/// server's log, without showing them the error. Like Next's, the same
/// error gives the same digest, but only within one server process: the
/// hash is keyed per process, so a digest can't be matched to a guessed
/// message offline.
fn digest(error: &Error) -> String {
    static KEY: OnceLock<RandomState> = OnceLock::new();
    let mut hasher = KEY.get_or_init(RandomState::new).build_hasher();
    format!("{error:#}").hash(&mut hasher);
    // Ten digits or fewer, like Next's digests.
    (hasher.finish() % 10_000_000_000).to_string()
}
