//! Forbidden and Unauthorized are never logged as failures, whether a
//! boundary renders them or the framework's built-in page does.
//!
//! On its own in this binary: `tracing` caches whether a log line has a
//! subscriber across threads, so a test on another thread with none could
//! hide this one's lines.

use std::io;
use std::sync::{Arc, Mutex};

use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::util::SubscriberInitExt as _;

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
