//! The tracer path through the real `cargo next` binary: `new`, the new
//! app's own `next-test` test, then `dev` serving its home page.
//!
//! The generated app depends on this checkout's crates, and every run builds
//! into one shared target folder, so only the first run compiles everything.

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{Ipv4Addr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

/// Generous, because the first run compiles hyper, tokio and the app.
const BUILD_TIMEOUT: Duration = Duration::from_secs(600);

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// `cargo next <args>` in `dir`, building into the shared target folder.
fn cargo_next(dir: &Path, args: &[&str]) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_cargo-next"));
    cmd.arg("next")
        .args(args)
        .current_dir(dir)
        .env("CARGO_TARGET_DIR", repo_root().join("target/cli-tests"));
    cmd
}

fn free_port() -> u16 {
    std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// A raw HTTP/1.1 GET, so the test needs no HTTP client. Returns the head
/// and the body.
fn get(port: u16, path: &str) -> (String, String) {
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: localhost:{port}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    let (head, body) = response
        .split_once("\r\n\r\n")
        .expect("a complete HTTP response");
    (head.to_owned(), body.to_owned())
}

/// Stops `cargo next dev` the way Ctrl-C does, then waits for it.
struct Dev(Child);

impl Drop for Dev {
    fn drop(&mut self) {
        let _ = Command::new("kill")
            .arg("-INT")
            .arg(self.0.id().to_string())
            .status();
        let _ = self.0.wait();
    }
}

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
        ".gitignore",
    ] {
        assert!(app.join(file).is_file(), "missing {file}");
    }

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
    let test = Command::new(env!("CARGO"))
        .args(["test", "--quiet"])
        .current_dir(&app)
        .env("CARGO_TARGET_DIR", root.join("target/cli-tests"))
        .output()
        .unwrap();
    assert!(
        test.status.success(),
        "the app's tests failed:\n{}\n{}",
        String::from_utf8_lossy(&test.stdout),
        String::from_utf8_lossy(&test.stderr)
    );
    assert!(String::from_utf8_lossy(&test.stdout).contains("1 passed"));

    // `cargo next dev` builds the app and serves it through its proxy.
    let port = free_port();
    let mut child = cargo_next(&app, &["dev", "--port", &port.to_string()])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let dev = Dev(child);
    let (ready_tx, ready_rx) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            if line.contains("Local:") {
                let _ = ready_tx.send(());
            }
        }
    });
    ready_rx
        .recv_timeout(BUILD_TIMEOUT)
        .expect("cargo next dev never reported its URL");

    let (head, body) = get(port, "/");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(
        head.to_ascii_lowercase()
            .contains("content-type: text/html; charset=utf-8"),
        "{head}"
    );
    assert!(body.starts_with("<!DOCTYPE html>"), "{body}");
    assert!(body.contains("<h1>Hello from next.rs</h1>"), "{body}");

    let (head, _) = get(port, "/no-such-page");
    assert!(head.starts_with("HTTP/1.1 404"), "{head}");

    drop(dev);
}
