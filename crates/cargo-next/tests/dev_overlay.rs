//! The `cargo next dev` error overlay: a failed rebuild, or a server that
//! crashes on startup, shows in the browser instead of a stale page, and the
//! tab reloads by itself once the app builds and starts again.
//!
//! These tests wait on events (an SSE message, a line on stdout), never on
//! fixed sleeps.

mod common;

use std::path::Path;

use common::{Dev, EventStream, get_document, new_app};

const EVENTS: &str = "/_next/dev/events";
const DEV_SCRIPT: &str = r#"<script src="/_next/dev/client.js"></script>"#;

/// The page `cargo next new` generates, with `text` in its heading.
fn write_home_page(app: &Path, text: &str) {
    std::fs::write(
        app.join("app/page.rs"),
        format!(
            "use next::{{View, rsx}};\n\n\
             pub fn page() -> impl View {{\n    rsx! {{ main {{ h1 {{ \"{text}\" }} }} }}\n}}\n"
        ),
    )
    .unwrap();
}

fn assert_reload(tab: &EventStream) {
    let event = tab.next();
    assert!(event.starts_with("event: reload\n"), "{event}");
}

#[test]
fn a_type_error_shows_the_overlay_until_the_page_is_fixed() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "type-error");
    let dev = Dev::start(&app);
    let tab = EventStream::open(dev.port, EVENTS);

    // Line 4, so the overlay has a line to point at.
    std::fs::write(
        app.join("app/page.rs"),
        "use next::{View, rsx};\n\n\
         pub fn page() -> impl View {\n    let count: u32 = \"three\";\n    \
         rsx! { main { h1 { \"{count}\" } } }\n}\n",
    )
    .unwrap();
    // The open tab leaves its now stale page for the overlay.
    assert_reload(&tab);

    let (head, body) = get_document(dev.port, "/");
    assert!(head.starts_with("HTTP/1.1 500"), "{head}");
    assert!(
        head.to_ascii_lowercase()
            .contains("content-type: text/html; charset=utf-8"),
        "{head}"
    );
    assert!(body.starts_with("<!DOCTYPE html>"), "{body}");
    assert!(body.contains("mismatched types"), "{body}");
    assert!(body.contains("app/page.rs:4:"), "{body}");
    // The overlay listens for the next good build.
    assert!(body.contains(DEV_SCRIPT), "{body}");

    write_home_page(&app, "Fixed");
    assert_reload(&tab);
    let (head, body) = get_document(dev.port, "/");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(body.contains("<h1>Fixed</h1>"), "{body}");
}

#[test]
fn a_route_codegen_error_from_build_rs_shows_in_the_overlay() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "codegen-error");
    let dev = Dev::start(&app);
    let tab = EventStream::open(dev.port, EVENTS);

    // A Route group adds nothing to the URL, so this page also serves `/`.
    let group = app.join("app/(shop)");
    std::fs::create_dir(&group).unwrap();
    std::fs::copy(app.join("app/page.rs"), group.join("page.rs")).unwrap();
    assert_reload(&tab);

    let (head, body) = get_document(dev.port, "/");
    assert!(head.starts_with("HTTP/1.1 500"), "{head}");
    assert!(
        body.contains("app/page.rs and app/(shop)/page.rs both serve `/`"),
        "{body}"
    );
    // Only the build script's error, not cargo's report around it.
    assert!(!body.contains("--- stdout"), "{body}");
    assert!(body.contains(DEV_SCRIPT), "{body}");

    std::fs::remove_dir_all(&group).unwrap();
    assert_reload(&tab);
    let (head, body) = get_document(dev.port, "/");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(body.contains("<h1>Hello from next.rs</h1>"), "{body}");
}
