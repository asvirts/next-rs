//! Helpers for running the real `cargo next` binary against generated apps.

#![allow(dead_code)] // Each test file uses only some of these.

use std::io::{Read as _, Write as _};
use std::net::{Ipv4Addr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// Generous, because the first run compiles hyper, tokio and the app.
pub const BUILD_TIMEOUT: Duration = Duration::from_secs(600);

pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// The target folder every CLI test builds into, so only the first run
/// compiles everything.
pub fn target_dir() -> PathBuf {
    repo_root().join("target/cli-tests")
}

/// `cargo next <args>` in `dir`, building into the shared target folder.
pub fn cargo_next(dir: &Path, args: &[&str]) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_cargo-next"));
    cmd.arg("next")
        .args(args)
        .current_dir(dir)
        .env("CARGO_TARGET_DIR", target_dir());
    cmd
}

/// Plain `cargo <args>` in `dir`, building into the shared target folder.
pub fn cargo(dir: &Path, args: &[&str]) -> Command {
    let mut cmd = Command::new(env!("CARGO"));
    cmd.args(args)
        .current_dir(dir)
        .env("CARGO_TARGET_DIR", target_dir());
    cmd
}

/// Runs `cargo next new <name>` in `parent` against this checkout's crates
/// and returns the new app's folder.
pub fn new_app(parent: &Path, name: &str) -> PathBuf {
    let root = repo_root();
    let out = cargo_next(
        parent,
        &["new", name, "--next-path", root.to_str().unwrap()],
    )
    .output()
    .unwrap();
    assert!(
        out.status.success(),
        "new failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    parent.join(name)
}

pub fn free_port() -> u16 {
    std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// A raw HTTP/1.1 GET, so the tests need no HTTP client. Returns the head
/// and the body.
pub fn get(port: u16, path: &str) -> (String, String) {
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

/// Sends `signal` (`INT`, `TERM`, …) to the process `pid`.
pub fn kill(pid: u32, signal: &str) {
    let status = Command::new("kill")
        .arg(format!("-{signal}"))
        .arg(pid.to_string())
        .status()
        .unwrap();
    assert!(status.success(), "kill -{signal} {pid} failed");
}
