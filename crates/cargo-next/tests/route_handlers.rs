//! Route handlers through the real `cargo next start` binary, on the
//! `handlers` fixture that `TestApp` also drives: a JSON handler, a POST
//! handler that reads its body, and a failure that shows only its digest.

mod common;

use common::{Start, fixture, get, header, post};

#[test]
fn start_serves_json_reads_a_posted_body_and_hides_a_failure_behind_its_digest() {
    let mut server = Start::run(&fixture("handlers"));
    let (json_head, json) = get(server.port, "/api/items/7");
    let (post_head, posted) = post(
        server.port,
        "/api/echo/json",
        "application/json",
        br#"{"id":"pen","count":2}"#,
    );
    let (failed_head, failed) = get(server.port, "/api/outcome/failure");
    let (status, log) = server.stop();
    assert!(status.success(), "start exited with {status}:\n{log}");

    assert!(json_head.starts_with("HTTP/1.1 200"), "{json_head}");
    assert_eq!(header(&json_head, "content-type"), Some("application/json"));
    assert_eq!(json, r#"{"id":"7","count":1}"#);

    assert!(post_head.starts_with("HTTP/1.1 200"), "{post_head}");
    assert_eq!(posted, r#"{"id":"pen","count":3}"#);

    assert!(failed_head.starts_with("HTTP/1.1 500"), "{failed_head}");
    assert_eq!(
        header(&failed_head, "content-type"),
        Some("text/plain; charset=utf-8")
    );
    assert!(!failed.contains("the feed is down"), "{failed}");
    let (_, digest) = failed
        .trim_end()
        .split_once("Digest: ")
        .unwrap_or_else(|| panic!("no digest in:\n{failed}"));
    let line = log
        .lines()
        .find(|line| line.contains(digest))
        .unwrap_or_else(|| panic!("the log doesn't mention digest {digest}:\n{log}"));
    assert!(line.contains("the feed is down"), "{line}");
    assert_eq!(
        log.matches(digest).count(),
        1,
        "logged more than once:\n{log}"
    );
}
