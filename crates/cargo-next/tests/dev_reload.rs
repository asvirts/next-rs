//! The `cargo next dev` reload loop: saving a file rebuilds the Server build,
//! restarts the child server and reloads every open tab over SSE.
//!
//! These tests wait on events (a line on stdout, an SSE message), never on
//! fixed sleeps.

mod common;

use std::path::Path;

use common::{Dev, EventStream, get, new_app};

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

#[test]
fn editing_the_home_page_reloads_open_tabs_with_the_new_html() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "reload");
    let dev = Dev::start(&app);

    // Documents from `dev` load the dev script at the end of `body`, and the
    // proxy serves it.
    let (_, body) = get(dev.port, "/");
    let script = r#"<script src="/_next/dev/client.js"></script></body>"#;
    assert!(body.contains(script), "{body}");
    let (head, js) = get(dev.port, "/_next/dev/client.js");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(
        head.to_ascii_lowercase()
            .contains("content-type: text/javascript"),
        "{head}"
    );
    assert!(js.contains("/_next/dev/events"), "{js}");

    let tab = EventStream::open(dev.port, "/_next/dev/events");
    write_home_page(&app, "Edited");
    assert!(tab.next().starts_with("event: reload\n"));

    let (head, body) = get(dev.port, "/");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(body.contains("<h1>Edited</h1>"), "{body}");
    assert!(body.contains(script), "{body}");
}
