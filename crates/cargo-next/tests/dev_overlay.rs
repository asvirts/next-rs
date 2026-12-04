//! The `cargo next dev` error overlay: a failed rebuild, or a server that
//! crashes on startup, shows in the browser instead of a stale page, and the
//! tab reloads by itself once the app builds and starts again.
//!
//! These tests wait on events (an SSE message, a line on stdout), never on
//! fixed sleeps.

mod common;

use std::path::Path;

use common::{
    Dev, EVENTS_PATH, EventStream, dev_script, get, get_document, new_app, write_home_page,
};

/// Writes a home page with a type error on line 4, so the overlay has a
/// line to point at.
fn write_type_error(app: &Path) {
    std::fs::write(
        app.join("app/page.rs"),
        "use next::{View, rsx};\n\n\
         pub fn page() -> impl View {\n    let count: u32 = \"three\";\n    \
         rsx! { main { h1 { \"{count}\" } } }\n}\n",
    )
    .unwrap();
}

/// Makes `app`'s server panic and exit as it starts, and returns its good
/// `src/lib.rs`.
///
/// The app registers a function the loader runs before `main`, as a
/// dependency's startup code would run. It panics, then exits as a
/// panicking `main` does.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn break_startup(app: &Path) -> String {
    let lib = app.join("src/lib.rs");
    let good_lib = std::fs::read_to_string(&lib).unwrap();
    std::fs::write(
        &lib,
        format!(
            "{good_lib}\n\
             #[used]\n\
             #[cfg_attr(target_os = \"macos\", unsafe(link_section = \"__DATA,__mod_init_func\"))]\n\
             #[cfg_attr(target_os = \"linux\", unsafe(link_section = \".init_array\"))]\n\
             static STARTUP: extern \"C\" fn() = startup;\n\n\
             extern \"C\" fn startup() {{\n    \
             let _ = std::panic::catch_unwind(|| panic!(\"DATABASE_URL is not set\"));\n    \
             std::process::exit(101);\n}}\n"
        ),
    )
    .unwrap();
    // Referenced from the page, so the linker keeps it.
    std::fs::write(
        app.join("app/page.rs"),
        "use next::{View, rsx};\n\n\
         pub fn page() -> impl View {\n    std::hint::black_box(&crate::STARTUP);\n    \
         rsx! { main { h1 { \"Never served\" } } }\n}\n",
    )
    .unwrap();
    good_lib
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
    let tab = EventStream::open(dev.port, EVENTS_PATH);

    write_type_error(&app);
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
    assert!(body.contains(&dev_script()), "{body}");

    // A request for anything but a document gets the errors as text.
    let (head, body) = get(dev.port, "/");
    assert!(head.starts_with("HTTP/1.1 500"), "{head}");
    assert!(
        head.to_ascii_lowercase()
            .contains("content-type: text/plain; charset=utf-8"),
        "{head}"
    );
    assert!(body.contains("app/page.rs:4:"), "{body}");
    assert!(body.contains("mismatched types"), "{body}");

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
    let tab = EventStream::open(dev.port, EVENTS_PATH);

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
    assert!(body.contains(&dev_script()), "{body}");

    std::fs::remove_dir_all(&group).unwrap();
    assert_reload(&tab);
    let (head, body) = get_document(dev.port, "/");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(body.contains("<h1>Hello from next.rs</h1>"), "{body}");
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn a_server_that_panics_on_startup_shows_its_exit_status_and_panic_in_the_overlay() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "startup-panic");
    let dev = Dev::start(&app);
    let tab = EventStream::open(dev.port, EVENTS_PATH);

    let good_lib = break_startup(&app);
    assert_reload(&tab);

    let (head, body) = get_document(dev.port, "/");
    assert!(head.starts_with("HTTP/1.1 500"), "{head}");
    assert!(body.contains("exit status: 101"), "{body}");
    assert!(body.contains("DATABASE_URL is not set"), "{body}");
    assert!(body.contains(&dev_script()), "{body}");

    std::fs::write(app.join("src/lib.rs"), good_lib).unwrap();
    write_home_page(&app, "Started");
    assert_reload(&tab);
    let (head, body) = get_document(dev.port, "/");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(body.contains("<h1>Started</h1>"), "{body}");
}

#[test]
fn an_instrumentation_init_that_fails_shows_its_error_in_the_overlay() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "init-fails");
    let instrumentation = app.join("instrumentation.rs");
    std::fs::write(
        &instrumentation,
        "pub async fn init() -> next::Result<()> {\n    \
         Err(next::Error::msg(\"DATABASE_URL is not set\"))\n}\n",
    )
    .unwrap();
    let dev = Dev::launch(&app);

    let (head, body) = get_document(dev.port, "/");
    assert!(head.starts_with("HTTP/1.1 500"), "{head}");
    assert!(body.contains("exit status: 1"), "{body}");
    assert!(
        body.contains("instrumentation.rs&#39;s `init` failed: DATABASE_URL is not set"),
        "{body}"
    );

    // Fixing instrumentation.rs alone rebuilds and restarts the server.
    let tab = EventStream::open(dev.port, EVENTS_PATH);
    std::fs::write(&instrumentation, "pub async fn init() {}\n").unwrap();
    assert_reload(&tab);
    let (head, _) = get_document(dev.port, "/");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
}

#[test]
fn a_broken_first_build_shows_the_overlay_and_dev_stays_up_until_it_is_fixed() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "broken-first-build");
    write_type_error(&app);
    let dev = Dev::launch(&app);

    // A request sent during the first build waits for it, then gets the
    // overlay.
    let (head, body) = get_document(dev.port, "/");
    assert!(head.starts_with("HTTP/1.1 500"), "{head}");
    assert!(body.contains("mismatched types"), "{body}");
    assert!(body.contains("app/page.rs:4:"), "{body}");
    assert!(body.contains(&dev_script()), "{body}");

    let tab = EventStream::open(dev.port, EVENTS_PATH);
    write_home_page(&app, "Fixed");
    assert_reload(&tab);
    let (head, body) = get_document(dev.port, "/");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(body.contains("<h1>Fixed</h1>"), "{body}");
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn a_server_that_panics_on_its_first_start_shows_in_the_overlay_and_dev_stays_up() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "first-start-panic");
    let good_lib = break_startup(&app);
    let dev = Dev::launch(&app);

    let (head, body) = get_document(dev.port, "/");
    assert!(head.starts_with("HTTP/1.1 500"), "{head}");
    assert!(body.contains("exit status: 101"), "{body}");
    assert!(body.contains("DATABASE_URL is not set"), "{body}");

    let tab = EventStream::open(dev.port, EVENTS_PATH);
    std::fs::write(app.join("src/lib.rs"), good_lib).unwrap();
    write_home_page(&app, "Started");
    assert_reload(&tab);
    let (head, body) = get_document(dev.port, "/");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(body.contains("<h1>Started</h1>"), "{body}");
}
