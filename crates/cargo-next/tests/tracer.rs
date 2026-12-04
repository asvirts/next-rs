//! The tracer path through the real `cargo next` binary: `new`, the new
//! app's own `next-test` test, then `dev` serving its home page.
//!
//! The generated app depends on this checkout's crates, and every run builds
//! into one shared target folder, so only the first run compiles everything.

mod common;

use common::{Dev, cargo, cargo_next, get, repo_root};

#[test]
fn new_then_test_then_dev_serves_the_home_page() {
    let tmp = tempfile::tempdir().unwrap();
    let root = repo_root();

    // `cargo next new hello` scaffolds the skeleton.
    let out = cargo_next(
        tmp.path(),
        &["new", "hello", "--next-path", root.to_str().unwrap()],
    )
    .output()
    .unwrap();
    assert!(
        out.status.success(),
        "new failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let app = tmp.path().join("hello");
    for file in [
        "Cargo.toml",
        "build.rs",
        "src/lib.rs",
        "app/layout.rs",
        "app/page.rs",
        "tests/home.rs",
        "next.toml",
        ".gitignore",
    ] {
        assert!(app.join(file).is_file(), "missing {file}");
    }
    // The App config names its Adapter, and lets coding agents draft
    // reports about next.rs (ADR-0011).
    let config = next_config::load(&app).unwrap();
    assert_eq!(config.adapter.name, next_config::Adapter::Hyper);
    assert!(config.agent_feedback);
    // Local .env files hold secrets, so git ignores them, as in a new Next
    // app.
    let gitignore = std::fs::read_to_string(app.join(".gitignore")).unwrap();
    assert!(
        gitignore.lines().any(|line| line == ".env*.local"),
        "{gitignore}"
    );

    // It refuses a folder that already has files in it.
    let again = cargo_next(
        tmp.path(),
        &["new", "hello", "--next-path", root.to_str().unwrap()],
    )
    .output()
    .unwrap();
    assert!(!again.status.success());
    assert!(String::from_utf8_lossy(&again.stderr).contains("isn't empty"));

    // The new app's own next-test test passes under plain cargo.
    let test = cargo(&app, &["test", "--quiet"]).output().unwrap();
    assert!(
        test.status.success(),
        "the app's tests failed:\n{}\n{}",
        String::from_utf8_lossy(&test.stdout),
        String::from_utf8_lossy(&test.stderr)
    );
    assert!(String::from_utf8_lossy(&test.stdout).contains("1 passed"));

    // `cargo next dev` builds the app and serves it through its proxy.
    let dev = Dev::start(&app);
    let port = dev.port;

    let (head, body) = get(port, "/");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(
        head.to_ascii_lowercase()
            .contains("content-type: text/html; charset=utf-8"),
        "{head}"
    );
    assert!(body.starts_with("<!DOCTYPE html>"), "{body}");
    assert!(body.contains("<h1>Hello from next.rs</h1>"), "{body}");
    // The framework writes the charset and viewport tags; the skeleton's
    // layout doesn't write them again.
    assert_eq!(body.matches("<meta charset").count(), 1, "{body}");
    assert_eq!(body.matches(r#"name="viewport""#).count(), 1, "{body}");

    let (head, _) = get(port, "/no-such-page");
    assert!(head.starts_with("HTTP/1.1 404"), "{head}");
}
