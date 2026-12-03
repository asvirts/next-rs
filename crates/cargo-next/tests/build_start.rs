//! `cargo next build` and `cargo next start` for the hyper Adapter, through
//! the real binary against a generated app.

mod common;

use std::io::{BufRead as _, BufReader, Read as _};
use std::path::Path;
use std::process::{Child, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread::JoinHandle;

use common::{
    BUILD_TIMEOUT, add_public_files, assert_serves_public_files, cargo, cargo_next, free_port, get,
    kill, new_app, target_dir,
};

/// What `cargo next build` prints when it builds, and so what `start` prints
/// when it has to build first.
const BUILDING: &str = "Creating an optimized production build";

/// A running `cargo next start`.
struct Start {
    child: Option<Child>,
    stderr: Option<JoinHandle<String>>,
    port: u16,
}

impl Start {
    /// Runs `cargo next start` in `app` and waits until it serves.
    fn run(app: &Path) -> Self {
        let port = free_port();
        let mut child = cargo_next(app, &["start", "--port", &port.to_string()])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let stdout = child.stdout.take().unwrap();
        let mut stderr = child.stderr.take().unwrap();
        let stderr = std::thread::spawn(move || {
            let mut text = String::new();
            let _ = stderr.read_to_string(&mut text);
            text
        });
        let (ready_tx, ready_rx) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if line.contains("Local:") {
                    let _ = ready_tx.send(());
                }
            }
        });
        let mut start = Self {
            child: Some(child),
            stderr: Some(stderr),
            port,
        };
        if ready_rx.recv_timeout(BUILD_TIMEOUT).is_err() {
            let (status, stderr) = start.stop();
            panic!("cargo next start never reported its URL ({status}):\n{stderr}");
        }
        start
    }

    /// Stops the server with SIGTERM, as a process manager would, and
    /// returns its exit status and everything it wrote to stderr.
    fn stop(&mut self) -> (ExitStatus, String) {
        let mut child = self.child.take().expect("not stopped yet");
        kill(child.id(), "TERM");
        let status = child.wait().unwrap();
        let stderr = self.stderr.take().unwrap().join().unwrap();
        (status, stderr)
    }
}

impl Drop for Start {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// Writes a test into `app` that saves the document `TestApp` renders for
/// `/` to the file named by `NEXT_RS_DOC_OUT`.
fn add_document_dump_test(app: &Path) {
    std::fs::write(
        app.join("tests/dump_home.rs"),
        r#"#[next_test::test]
async fn dump_home() {
    let res = next_test::app!().get("/").await;
    std::fs::write(std::env::var("NEXT_RS_DOC_OUT").unwrap(), res.text()).unwrap();
}
"#,
    )
    .unwrap();
}

#[test]
fn build_then_start_serves_what_test_app_sees_and_rebuilds_only_when_stale() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "shipit");
    add_public_files(&app);
    add_document_dump_test(&app);

    // `cargo next build` writes the server binary and `static/` to the
    // hyper output folder.
    let out = cargo_next(&app, &["build"]).output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "build failed:\n{stderr}");
    assert!(stderr.contains(BUILDING), "{stderr}");
    let output = target_dir().join("next/hyper");
    let binary = output.join(format!("shipit{}", std::env::consts::EXE_SUFFIX));
    assert!(binary.is_file(), "no server binary at {}", binary.display());
    assert_eq!(
        std::fs::read_to_string(output.join("static/images/logo.svg")).unwrap(),
        r#"<svg xmlns="http://www.w3.org/2000/svg"/>"#
    );
    // The server reads `static/`, not the app's `public/`: an edit to the
    // output (which `start` doesn't check for staleness) shows up.
    std::fs::write(output.join("static/robots.txt"), "User-agent: static\n").unwrap();

    // The document TestApp renders for `/`.
    let doc_path = tmp.path().join("home.html");
    let test = cargo(&app, &["test", "--quiet", "--test", "dump_home"])
        .env("NEXT_RS_DOC_OUT", &doc_path)
        .output()
        .unwrap();
    assert!(
        test.status.success(),
        "the app's test failed:\n{}\n{}",
        String::from_utf8_lossy(&test.stdout),
        String::from_utf8_lossy(&test.stderr)
    );
    let expected = std::fs::read_to_string(&doc_path).unwrap();

    // `cargo next start` serves the same document without building again,
    // and exits cleanly on SIGTERM.
    let mut server = Start::run(&app);
    let (head, body) = get(server.port, "/");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert_eq!(body, expected);
    assert_serves_public_files(server.port, "User-agent: static\n");
    let (status, stderr) = server.stop();
    assert!(status.success(), "start exited with {status}:\n{stderr}");
    assert!(
        !stderr.contains(BUILDING),
        "start rebuilt a fresh build:\n{stderr}"
    );

    // After an edit, `start` builds first and serves the change.
    let page = app.join("app/page.rs");
    let source = std::fs::read_to_string(&page).unwrap();
    std::fs::write(&page, source.replace("Hello from next.rs", "Shipped")).unwrap();
    let mut server = Start::run(&app);
    let (_, body) = get(server.port, "/");
    assert!(body.contains("<h1>Shipped</h1>"), "{body}");
    let (status, stderr) = server.stop();
    assert!(status.success(), "start exited with {status}:\n{stderr}");
    assert!(stderr.contains(BUILDING), "start didn't rebuild:\n{stderr}");
}

#[test]
fn a_page_and_a_public_file_at_the_same_url_fail_the_build() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "clash");
    std::fs::create_dir_all(app.join("app/about")).unwrap();
    std::fs::write(
        app.join("app/about/page.rs"),
        "use next::{View, rsx};\n\npub fn page() -> impl View {\n    rsx! { h1 { \"About\" } }\n}\n",
    )
    .unwrap();
    std::fs::create_dir(app.join("public")).unwrap();
    std::fs::write(app.join("public/about"), "a file, not a page").unwrap();

    let out = cargo_next(&app, &["build"]).output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "the build succeeded:\n{stderr}");
    let page = Path::new("app").join("about").join("page.rs");
    let file = Path::new("public").join("about");
    let error = stderr
        .lines()
        .find(|l| l.contains("both serve `/about`"))
        .unwrap_or_else(|| panic!("no conflict error:\n{stderr}"));
    assert!(error.contains(page.to_str().unwrap()), "{error}");
    assert!(error.contains(file.to_str().unwrap()), "{error}");
}
