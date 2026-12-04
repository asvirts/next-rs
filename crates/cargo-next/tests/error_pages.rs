//! The built-in 500 through the real `cargo next` binary, on the `errors`
//! fixture that `TestApp` also drives: production shows a digest and logs the
//! full error next to it, and dev shows the full error.

mod common;

use common::{Dev, Start, dev_script, fixture, get};

/// The failing page's error, as its source chain.
const ERROR: &str = "couldn't load the dashboard";
const CAUSE: &str = "the database refused the connection";

/// The digest a production 500 shows, from its `Digest: ` line.
fn digest(body: &str) -> String {
    let (_, rest) = body
        .split_once("Digest: ")
        .unwrap_or_else(|| panic!("no digest in:\n{body}"));
    let digest: String = rest
        .chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect();
    assert!(!digest.is_empty(), "an empty digest in:\n{body}");
    digest
}

#[test]
fn start_serves_a_digest_and_logs_the_full_error_next_to_it() {
    let mut server = Start::run(&fixture("errors"));
    let (head, body) = get(server.port, "/failing");
    let (caught_head, caught) = get(server.port, "/caught");
    let (status, log) = server.stop();
    assert!(status.success(), "start exited with {status}:\n{log}");

    assert!(head.starts_with("HTTP/1.1 500"), "{head}");
    assert!(!body.contains(ERROR) && !body.contains(CAUSE), "{body}");
    let digest = digest(&body);

    let line = log
        .lines()
        .find(|line| line.contains(&digest))
        .unwrap_or_else(|| panic!("the log doesn't mention digest {digest}:\n{log}"));
    assert!(
        line.contains(&format!("{ERROR}: {CAUSE}")),
        "the log line for digest {digest} lacks the full error:\n{line}"
    );

    // A page that prints an error with `{error}` shows only its digest, the
    // same one the 500 showed for the same error.
    assert!(caught_head.starts_with("HTTP/1.1 200"), "{caught_head}");
    assert!(
        caught.contains(&format!(r#"<p id="caught">{digest}</p>"#)),
        "{caught}"
    );
    assert!(
        !caught.contains(ERROR) && !caught.contains(CAUSE),
        "{caught}"
    );
}

#[test]
fn dev_shows_the_full_error() {
    let dev = Dev::start(&fixture("errors"));
    let (head, body) = get(dev.port, "/failing");

    assert!(head.starts_with("HTTP/1.1 500"), "{head}");
    assert!(body.contains(ERROR) && body.contains(CAUSE), "{body}");
    assert!(!body.contains("Digest: "), "{body}");
    // The tab reloads once a fix is built.
    assert!(body.contains(&format!("{}</body>", dev_script())), "{body}");
}

#[test]
fn start_shows_only_the_digest_in_an_error_rs_and_logs_the_full_error_once() {
    let mut server = Start::run(&fixture("boundaries"));
    // The shop's layout fails, and the root error.rs prints `{error}`.
    let (head, body) = get(server.port, "/shop");
    let (status, log) = server.stop();
    assert!(status.success(), "start exited with {status}:\n{log}");

    let message = "number too large to fit in target type";
    assert!(head.starts_with("HTTP/1.1 500"), "{head}");
    assert!(body.contains("<header>root layout</header>"), "{body}");
    assert!(!body.contains(message), "{body}");
    let (_, rest) = body
        .split_once(r#"<p id="error">"#)
        .unwrap_or_else(|| panic!("no error.rs output in:\n{body}"));
    let digest: String = rest.chars().take_while(char::is_ascii_digit).collect();
    assert!(
        !digest.is_empty() && rest[digest.len()..].starts_with("</p>"),
        "{body}"
    );

    let lines: Vec<&str> = log.lines().filter(|l| l.contains(&digest)).collect();
    assert_eq!(lines.len(), 1, "digest {digest} isn't logged once:\n{log}");
    assert!(lines[0].contains(message), "{}", lines[0]);
}

#[test]
fn start_shows_only_the_digest_in_global_error_rs_and_logs_the_full_error_once() {
    let mut server = Start::run(&fixture("global_error"));
    // The root layout fails, so global_error.rs is the whole document.
    let (head, body) = get(server.port, "/dashboard");
    let (status, log) = server.stop();
    assert!(status.success(), "start exited with {status}:\n{log}");

    let message = "number too large to fit in target type";
    assert!(head.starts_with("HTTP/1.1 500"), "{head}");
    assert!(
        body.starts_with("<!DOCTYPE html><html lang=\"en\">"),
        "{body}"
    );
    assert!(body.contains("<h1>Something went wrong</h1>"), "{body}");
    assert!(!body.contains(message), "{body}");
    let (_, rest) = body
        .split_once(r#"<p id="error">"#)
        .unwrap_or_else(|| panic!("no global_error.rs output in:\n{body}"));
    let digest: String = rest.chars().take_while(char::is_ascii_digit).collect();
    assert!(
        !digest.is_empty() && rest[digest.len()..].starts_with("</p>"),
        "{body}"
    );

    let lines: Vec<&str> = log.lines().filter(|l| l.contains(&digest)).collect();
    assert_eq!(lines.len(), 1, "digest {digest} isn't logged once:\n{log}");
    assert!(lines[0].contains(message), "{}", lines[0]);
}
