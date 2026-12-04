//! `.env` loading through the real `cargo next` binary: each command loads
//! its mode's files into the server's environment in Next's order, a real
//! environment variable beats every file and is used to expand references,
//! and `dev` restarts the server without a build when a `.env` file changes.

mod common;

use std::path::Path;

use common::{Dev, EVENTS_PATH, EventStream, Start, get, new_app};

/// A home page that prints `GREETING`, `REAL_VAR` and `EXPANDED`.
fn write_env_page(app: &Path) {
    std::fs::write(
        app.join("app/page.rs"),
        r#"use next::{View, rsx};

fn var(name: &str) -> String {
    next::env(name)
        .expect("pages render inside a request")
        .unwrap_or_else(|| "unset".to_owned())
}

pub fn page() -> impl View {
    let greeting = var("GREETING");
    let real = var("REAL_VAR");
    let expanded = var("EXPANDED");
    rsx! {
        main {
            p { id: "greeting", {greeting} }
            p { id: "real", {real} }
            p { id: "expanded", {expanded} }
        }
    }
}
"#,
    )
    .unwrap();
}

/// Writes `GREETING="from <name>"` and `REAL_VAR="from <name>"` to each
/// named `.env` file in `app`.
fn write_env_files(app: &Path, names: &[&str]) {
    for name in names {
        std::fs::write(
            app.join(name),
            format!("GREETING=\"from {name}\"\nREAL_VAR=\"from {name}\"\n"),
        )
        .unwrap();
    }
}

fn greeting(body: &str) -> &str {
    let start = body
        .find(r#"<p id="greeting">"#)
        .unwrap_or_else(|| panic!("no greeting in {body}"))
        + r#"<p id="greeting">"#.len();
    let end = start + body[start..].find("</p>").unwrap();
    &body[start..end]
}

#[test]
fn dev_loads_development_env_files_and_restarts_without_a_build_when_one_changes() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "devenv");
    write_env_page(&app);
    write_env_files(
        &app,
        &[
            ".env",
            ".env.development",
            ".env.local",
            ".env.development.local",
            ".env.production",
            ".env.test",
        ],
    );
    let dev = Dev::launch_with_env(&app, &[("REAL_VAR", "real")]);
    // The files it loaded, highest precedence first, as `next dev` lists them.
    assert_eq!(
        dev.next_line(),
        "  - Environments: .env.development.local, .env.local, .env.development, .env"
    );
    dev.wait_for_line(|l| l.contains("Ready in"));

    let (head, body) = get(dev.port, "/");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert_eq!(greeting(&body), "from .env.development.local");
    assert!(body.contains(r#"<p id="real">real</p>"#), "{body}");

    // Each change below is one file operation, so it makes one restart and
    // one reload.
    let tab = EventStream::open(dev.port, EVENTS_PATH);

    // Lower files fill in what higher ones leave out.
    std::fs::remove_file(app.join(".env.development.local")).unwrap();
    assert!(tab.next().starts_with("event: reload\n"));
    let (_, body) = get(dev.port, "/");
    assert_eq!(greeting(&body), "from .env.local");

    std::fs::write(app.join(".env.local"), "GREETING=\"edited .env.local\"\n").unwrap();
    assert!(tab.next().starts_with("event: reload\n"));
    let (_, body) = get(dev.port, "/");
    assert_eq!(greeting(&body), "edited .env.local");
    assert!(body.contains(r#"<p id="real">real</p>"#), "{body}");

    // Both changes restarted the server, and neither started a cargo build.
    // A restart ends with "Restarted in", a rebuild with "Compiled in".
    let mut printed = Vec::new();
    for _ in 0..2 {
        printed
            .push(dev.wait_for_line(|l| l.contains("Restarted in") || l.contains("Compiled in")));
    }
    while let Ok(line) = dev.stdout.try_recv() {
        printed.push(line);
    }
    assert!(
        printed.iter().all(|l| !l.contains("Compiled in")),
        "a .env change started a build: {printed:#?}"
    );
}

#[test]
fn start_loads_production_env_files_and_a_real_variable_wins() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "startenv");
    write_env_page(&app);
    write_env_files(
        &app,
        &[
            ".env",
            ".env.production",
            ".env.development",
            ".env.development.local",
            ".env.test",
        ],
    );
    // References read the real environment, then the file of highest
    // precedence.
    let dot_env = std::fs::read_to_string(app.join(".env")).unwrap();
    std::fs::write(
        app.join(".env"),
        format!("{dot_env}EXPANDED=\"${{GREETING}}, $REAL_VAR\"\n"),
    )
    .unwrap();
    let server = Start::run_with_env(&app, &[("REAL_VAR", "real")]);
    // After `- Local:` and, on a machine with a network, `- Network:`.
    assert_eq!(
        server.wait_for_line(|l| !l.contains("- Network:")),
        "  - Environments: .env.production, .env"
    );

    let (head, body) = get(server.port, "/");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert_eq!(greeting(&body), "from .env.production");
    assert!(body.contains(r#"<p id="real">real</p>"#), "{body}");
    assert!(
        body.contains(r#"<p id="expanded">from .env.production, real</p>"#),
        "{body}"
    );
}
