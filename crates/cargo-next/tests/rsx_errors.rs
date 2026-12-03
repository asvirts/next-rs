//! `rsx!` syntax that belongs to islands fails an app's build through the real
//! `cargo next` binary, with a "not supported yet" error.

use std::io::{BufRead as _, BufReader};
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Generous, because the first run compiles the framework and the app.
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

/// Stops `cargo next dev` the way Ctrl-C does, if it's still running.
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
    let root = repo_root();
    let out = cargo_next(
        tmp.path(),
        &["new", "islands", "--next-path", root.to_str().unwrap()],
    )
    .output()
    .unwrap();
    assert!(
        out.status.success(),
        "new failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let app = tmp.path().join("islands");
    std::fs::write(app.join("app/page.rs"), ISLAND_ONLY_PAGE).unwrap();

    // The build's compiler errors go to stderr. Read until both appear or
    // `dev` exits; whether `dev` keeps running after a failed build is the
    // dev loop's business, not this test's.
    let mut child = cargo_next(&app, &["dev", "--port", &free_port().to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let stderr = child.stderr.take().unwrap();
    let dev = Dev(child);
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stderr).lines() {
            let Ok(line) = line else { break };
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let expected = [
        "event handlers (`onclick`) belong to islands (`#[client]`), which are not supported yet",
        "`bind_value` belongs to islands (`#[client]`), which are not supported yet",
    ];
    let deadline = Instant::now() + BUILD_TIMEOUT;
    let mut output = String::new();
    while !expected.iter().all(|e| output.contains(e)) {
        let left = deadline.saturating_duration_since(Instant::now());
        match rx.recv_timeout(left) {
            Ok(line) => {
                output.push_str(&line);
                output.push('\n');
            }
            Err(_) => break,
        }
    }
    drop(dev);

    for e in expected {
        assert!(output.contains(e), "missing `{e}` in:\n{output}");
    }
    assert!(output.contains("app/page.rs"), "{output}");
}
