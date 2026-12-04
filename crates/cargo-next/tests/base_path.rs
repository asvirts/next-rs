//! `cargo next dev` with `base_path` in next.toml: pages, the dev script, its
//! reload stream and the error overlay all live under the base path.
//!
//! These tests wait on events (an SSE message, a line on stdout), never on
//! fixed sleeps.

mod common;

use std::path::Path;

use common::{CLIENT_PATH, Dev, EVENTS_PATH, EventStream, get, get_document, new_app};

/// Sets `base_path` in the app's next.toml, keeping what `cargo next new`
/// wrote there.
fn set_base_path(app: &Path, base_path: &str) {
    let config = app.join("next.toml");
    let mut contents = std::fs::read_to_string(&config).unwrap();
    contents.push_str(&format!("base_path = {base_path:?}\n"));
    std::fs::write(config, contents).unwrap();
}

fn write_page(app: &Path, body: &str) {
    std::fs::write(
        app.join("app/page.rs"),
        format!("use next::{{View, rsx}};\n\npub fn page() -> impl View {{\n{body}\n}}\n"),
    )
    .unwrap();
}

fn assert_reload(tab: &EventStream) {
    let event = tab.next();
    assert!(event.starts_with("event: reload\n"), "{event}");
}

#[test]
fn dev_serves_pages_live_reload_and_the_overlay_under_the_base_path() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "base-path");
    set_base_path(&app, "/docs");
    write_page(&app, "    rsx! { main { h1 { \"Docs home\" } } }");
    let dev = Dev::start(&app);

    // The page, and the dev script it loads, live under the base path.
    let (head, body) = get(dev.port, "/docs");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(body.contains("<h1>Docs home</h1>"), "{body}");
    let script = next_server::dev::script_tag("/docs");
    assert!(script.contains("/docs/_next/dev/client.js"), "{script}");
    assert!(body.contains(&format!("{script}</body>")), "{body}");
    let (head, _) = get(dev.port, "/");
    assert!(head.starts_with("HTTP/1.1 404"), "{head}");

    let (head, js) = get(dev.port, &format!("/docs{CLIENT_PATH}"));
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(js.contains(&format!("/docs{EVENTS_PATH}")), "{js}");
    let (head, _) = get(dev.port, CLIENT_PATH);
    assert!(head.starts_with("HTTP/1.1 404"), "{head}");

    // An edit reloads the tab through the stream under the base path.
    let tab = EventStream::open(dev.port, &format!("/docs{EVENTS_PATH}"));
    write_page(&app, "    rsx! { main { h1 { \"Edited\" } } }");
    assert_reload(&tab);
    let (_, body) = get(dev.port, "/docs");
    assert!(body.contains("<h1>Edited</h1>"), "{body}");

    // A type error shows the overlay, which loads the dev script from under
    // the base path, so the tab reloads once it's fixed.
    write_page(
        &app,
        "    let count: u32 = \"three\";\n    rsx! { h1 { \"{count}\" } }",
    );
    assert_reload(&tab);
    let (head, body) = get_document(dev.port, "/docs");
    assert!(head.starts_with("HTTP/1.1 500"), "{head}");
    assert!(body.contains("mismatched types"), "{body}");
    assert!(body.contains(&script), "{body}");

    write_page(&app, "    rsx! { main { h1 { \"Fixed\" } } }");
    assert_reload(&tab);
    let (head, body) = get_document(dev.port, "/docs");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(body.contains("<h1>Fixed</h1>"), "{body}");
}
