//! NotFound and Redirect through the real `cargo next` binary, on the
//! `outcomes` fixture that `TestApp` also drives: they aren't failures, so
//! production answers them as it does in tests, with no digest and nothing
//! logged as an error.

mod common;

use common::{Dev, Start, fixture, get, header};

#[test]
fn start_answers_not_found_and_redirects_without_logging_a_failure() {
    let mut server = Start::run(&fixture("outcomes"));
    let (not_found_head, not_found) = get(server.port, "/blog/nope");
    let (unmatched_head, unmatched) = get(server.port, "/no-such-page");
    let (redirect_head, _) = get(server.port, "/old-about");
    let (permanent_head, _) = get(server.port, "/moved");
    let (status, log) = server.stop();
    assert!(status.success(), "start exited with {status}:\n{log}");

    assert!(
        not_found_head.starts_with("HTTP/1.1 404"),
        "{not_found_head}"
    );
    assert!(
        unmatched_head.starts_with("HTTP/1.1 404"),
        "{unmatched_head}"
    );
    assert_eq!(not_found, unmatched);
    assert!(!not_found.contains("Digest: "), "{not_found}");

    assert!(redirect_head.starts_with("HTTP/1.1 307"), "{redirect_head}");
    assert_eq!(header(&redirect_head, "location"), Some("/about"));
    assert!(
        permanent_head.starts_with("HTTP/1.1 308"),
        "{permanent_head}"
    );
    assert_eq!(header(&permanent_head, "location"), Some("/about"));

    assert!(!log.contains("failed to render"), "{log}");
}

#[test]
fn dev_answers_not_found_with_the_404_and_the_reload_script() {
    let dev = Dev::start(&fixture("outcomes"));
    let (head, body) = get(dev.port, "/blog/nope");
    let (redirect_head, _) = get(dev.port, "/find");

    assert!(head.starts_with("HTTP/1.1 404"), "{head}");
    assert!(body.contains("<h1>404</h1>"), "{body}");
    // The tab reloads once the page exists.
    assert!(
        body.contains(r#"<script src="/_next/dev/client.js"></script></body>"#),
        "{body}"
    );
    assert!(redirect_head.starts_with("HTTP/1.1 307"), "{redirect_head}");
    assert_eq!(
        header(&redirect_head, "location"),
        Some("/search?q=rust+lang#results")
    );
}
