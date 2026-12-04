//! Forbidden and unauthorized boundaries: a Segment's `forbidden.rs` or
//! `unauthorized.rs` replaces its region when anything inside it returns
//! Forbidden or Unauthorized, and renders inside the layouts above it with a
//! 403 or 401. Error boundaries let both past, and neither is logged.

use std::io;
use std::sync::{Arc, Mutex};

use next_test::TestResponse;
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::util::SubscriberInitExt;

/// Asserts that `res` answers `status` with the app's own page inside the
/// root and vault layouts, marked `noindex`, rather than a built-in page.
fn assert_vault_page(res: &TestResponse, status: u16) {
    assert_eq!(res.status(), status, "{}", res.text());
    let doc = res.html();
    assert_eq!(doc.select("title").text(), "Boundaries fixture", "{doc}");
    assert_eq!(
        doc.select(r#"head > meta[name="robots"]"#).attr("content"),
        Some("noindex"),
        "{doc}"
    );
    assert_eq!(doc.select(r#"meta[name="robots"]"#).len(), 1, "{doc}");
    assert_eq!(doc.select("body > header").text(), "root layout", "{doc}");
    assert_eq!(doc.select("body > footer").text(), "end", "{doc}");
    assert_eq!(doc.select("section.vault > nav").text(), "vault layout");
    assert!(doc.select("h1").is_empty(), "{doc}");
}

#[next_test::test]
async fn forbidden_renders_the_nearest_forbidden_rs_inside_the_layouts_with_a_403() {
    let res = next_test::app!().get("/vault/locked").await;

    assert_vault_page(&res, 403);
    let doc = res.html();
    assert_eq!(
        doc.select("section.vault > div.vault-forbidden > p").text(),
        "The vault is staff only."
    );
    // It went past the error.rs between the page and the forbidden.rs.
    assert!(doc.select(".locked-error").is_empty(), "{doc}");
    assert!(doc.select(".vault-unauthorized").is_empty(), "{doc}");
}

#[next_test::test]
async fn unauthorized_renders_the_nearest_unauthorized_rs_inside_the_layouts_with_a_401() {
    let res = next_test::app!().get("/vault/private").await;

    assert_vault_page(&res, 401);
    let doc = res.html();
    assert_eq!(
        doc.select("section.vault > div.vault-unauthorized > p")
            .text(),
        "Sign in to open the vault."
    );
    assert!(doc.select(".vault-forbidden").is_empty(), "{doc}");
}

#[next_test::test]
async fn unauthorized_with_no_unauthorized_rs_above_goes_past_error_rs_to_the_built_in_401() {
    let res = next_test::app!().get("/feed/members").await;

    assert_eq!(res.status(), 401, "{}", res.text());
    let doc = res.html();
    assert_eq!(
        doc.select("title").text(),
        "401: You're not authorized to access this page"
    );
    assert_eq!(
        doc.select(r#"meta[name="robots"]"#).attr("content"),
        Some("noindex"),
        "{doc}"
    );
    assert!(doc.select("body > header").is_empty(), "{doc}");
    assert!(doc.select(".feed-error").is_empty(), "{doc}");
    assert!(doc.select(".root-error").is_empty(), "{doc}");
}

#[next_test::test]
async fn forbidden_and_unauthorized_are_never_logged_as_failures() {
    let logs = Logs::default();
    let _logging = tracing_subscriber::fmt()
        .with_writer(logs.clone())
        .finish()
        .set_default();
    let app = next_test::app!();

    for path in ["/vault/locked", "/vault/private", "/feed/members"] {
        let res = app.get(path).await;
        assert!(res.status().is_client_error(), "{path}: {}", res.status());
        assert_eq!(logs.take(), "", "{path} logged");
    }
    // A failure an Error boundary catches is logged, so the capture works.
    assert_eq!(app.get("/blog").await.status(), 500);
    assert!(
        logs.take().contains("an Error boundary caught a failure"),
        "nothing logged for /blog"
    );
}

/// What the test's `tracing` subscriber has written.
#[derive(Clone, Default)]
struct Logs(Arc<Mutex<Vec<u8>>>);

impl Logs {
    /// Everything written since the last call.
    fn take(&self) -> String {
        String::from_utf8(std::mem::take(&mut *self.0.lock().unwrap())).unwrap()
    }
}

impl io::Write for Logs {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for Logs {
    type Writer = Logs;

    fn make_writer(&'a self) -> Logs {
        self.clone()
    }
}
