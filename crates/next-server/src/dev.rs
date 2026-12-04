//! What `cargo next dev` serves under Next's reserved `/_next/` prefix, and
//! the tag that loads its dev script. The dev proxy, the documents the dev
//! entry renders and the error overlay all take them from here.
//!
//! Like everything the app serves, they live under the app's `base_path`:
//! with `base_path = "/docs"`, the dev script is at
//! `/docs/_next/dev/client.js`.

/// Where `cargo next dev` serves the dev script, which reloads the page
/// when the app has been rebuilt, below the app's `base_path`.
pub const CLIENT_PATH: &str = "/_next/dev/client.js";

/// Where `cargo next dev` serves the SSE stream the dev script listens to,
/// below the app's `base_path`.
pub const EVENTS_PATH: &str = "/_next/dev/events";

/// The tag that loads the dev script, for an app served under `base_path`
/// (empty for none). Documents from the dev entry, and the dev error
/// overlay, end their `body` with it.
pub fn script_tag(base_path: &str) -> String {
    format!(r#"<script src="{base_path}{CLIENT_PATH}"></script>"#)
}
