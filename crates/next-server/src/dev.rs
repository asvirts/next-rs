//! What `cargo next dev` serves under Next's reserved `/_next/` prefix, and
//! the tag that loads its dev script. The dev proxy, the documents the dev
//! entry renders and the error overlay all take them from here.

/// Where `cargo next dev` serves the dev script, which reloads the page
/// when the app has been rebuilt.
pub const CLIENT_PATH: &str = "/_next/dev/client.js";

/// Where `cargo next dev` serves the SSE stream the dev script listens to.
pub const EVENTS_PATH: &str = "/_next/dev/events";

/// The tag that loads the dev script. Documents from the dev entry, and the
/// dev error overlay, end their `body` with it.
pub fn script_tag() -> String {
    format!(r#"<script src="{CLIENT_PATH}"></script>"#)
}
