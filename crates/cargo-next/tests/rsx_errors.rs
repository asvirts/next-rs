//! `rsx!` syntax that belongs to islands fails an app's build through the real
//! `cargo next` binary, with a "not supported yet" error.

mod common;

use common::{cargo_next, new_app};

const ISLAND_ONLY_PAGE: &str = r#"use next::{View, rsx};

pub fn page() -> impl View {
    rsx! { button { onclick: move |_| {}, "Like" } }
}

pub fn form() -> impl View {
    let name = String::new();
    rsx! { input { bind_value: name } }
}
"#;

#[test]
fn event_handlers_and_bind_fail_the_build_as_not_supported_yet() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "islands");
    std::fs::write(app.join("app/page.rs"), ISLAND_ONLY_PAGE).unwrap();

    let out = cargo_next(&app, &["build"]).output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);

    assert!(!out.status.success(), "the build passed:\n{stderr}");
    for expected in [
        "event handlers (`onclick`) belong to islands (`#[client]`), which are not supported yet",
        "`bind_value` belongs to islands (`#[client]`), which are not supported yet",
    ] {
        assert!(
            stderr.contains(expected),
            "missing `{expected}` in:\n{stderr}"
        );
    }
    assert!(stderr.contains("app/page.rs"), "{stderr}");
}

const STRING_HREF_PAGE: &str = r#"use next::{Link, View, rsx};

pub fn page() -> impl View {
    rsx! { Link { href: "/about", "About" } }
}
"#;

#[test]
fn a_link_to_a_string_fails_the_build_and_points_at_route() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "stringlink");
    std::fs::write(app.join("app/page.rs"), STRING_HREF_PAGE).unwrap();

    let out = cargo_next(&app, &["build"]).output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);

    assert!(!out.status.success(), "the build passed:\n{stderr}");
    assert!(
        stderr.contains("expected a `Route` or an `Href`, not `&str`"),
        "{stderr}"
    );
    assert!(stderr.contains("href: Route::About"), "{stderr}");
    assert!(stderr.contains("app/page.rs"), "{stderr}");
}
