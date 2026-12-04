//! A Late outcome that's a failure is logged once, with its digest, when it
//! happens; NotFound and a Redirect aren't failures and aren't logged.
//!
//! On its own in this binary: `tracing` caches whether a log line has a
//! subscriber across threads, so a test on another thread with none could
//! hide this one's lines.

mod common;

use std::io;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::util::SubscriberInitExt as _;

/// `path` with the Clock moving 1ms at a time: the Shell is sent before the
/// outcome happens.
fn late(path: &str) {
    common::get_stepping(&next_test::app!(), path, Duration::from_millis(1));
}

#[test]
fn a_late_failure_is_logged_once_with_its_digest() {
    let logs = Logs::default();
    let _logging = tracing_subscriber::fmt()
        .with_writer(logs.clone())
        .finish()
        .set_default();

    late("/widgets");
    let logged = logs.take();
    assert_eq!(logged.lines().count(), 1, "{logged}");
    assert!(
        logged.contains("an Error boundary caught a failure") && logged.contains("digest="),
        "{logged}"
    );

    late("/crash");
    let logged = logs.take();
    assert_eq!(logged.lines().count(), 1, "{logged}");
    assert!(
        logged.contains("global_error.rs caught a failure") && logged.contains("digest="),
        "{logged}"
    );

    late("/posts/draft");
    late("/away");
    assert_eq!(logs.take(), "", "outcomes aren't failures");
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
