//! A page with Suspense boundaries streams through the real servers: each
//! chunk reaches the client when it's sent, under `cargo next start` and
//! through `cargo next dev`'s proxy. A browser ends up with the document
//! `TestApp` sees, nested boundaries and Late outcomes included, and reveals
//! boundaries that finish close together at once.

mod common;

use std::io::{Read as _, Write as _};
use std::net::{Ipv4Addr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use common::{
    CLIENT_PATH, Dev, EVENTS_PATH, EventStream, Start, cargo, dev_script, fixture, get, header,
};

/// How long `/slow`'s boundary takes, less a margin for scheduling.
const SLOW: Duration = Duration::from_millis(800);

/// A response read off the socket as it arrived.
struct Timed {
    head: String,
    /// The decoded body.
    body: String,
    /// Each socket read: when it ended, from the request, and how far into
    /// the raw response it reached.
    reads: Vec<(Duration, usize)>,
    /// Where the body starts in the raw response.
    body_start: usize,
    raw: Vec<u8>,
}

impl Timed {
    /// A raw HTTP/1.1 GET whose reads are timed.
    fn get(port: u16, path: &str) -> Self {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        let started = Instant::now();
        write!(
            stream,
            "GET {path} HTTP/1.1\r\nHost: localhost:{port}\r\nAccept: text/html\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut raw = Vec::new();
        let mut reads = Vec::new();
        let mut buf = [0; 64 * 1024];
        loop {
            let n = stream.read(&mut buf).unwrap();
            if n == 0 {
                break;
            }
            raw.extend_from_slice(&buf[..n]);
            reads.push((started.elapsed(), raw.len()));
        }
        let end = raw
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .expect("a complete HTTP response");
        let head = String::from_utf8(raw[..end].to_vec()).unwrap();
        let body_start = end + 4;
        let body = if header(&head, "transfer-encoding") == Some("chunked") {
            dechunk(&raw[body_start..])
        } else {
            raw[body_start..].to_vec()
        };
        Self {
            head,
            body: String::from_utf8(body).unwrap(),
            reads,
            body_start,
            raw,
        }
    }

    /// When the read that brought the first `needle` in the raw response
    /// ended.
    fn arrived(&self, needle: &str) -> Duration {
        let at = self.raw[self.body_start..]
            .windows(needle.len())
            .position(|w| w == needle.as_bytes())
            .unwrap_or_else(|| panic!("no `{needle}` in {}", self.body))
            + self.body_start
            + needle.len();
        self.reads
            .iter()
            .find(|(_, reached)| *reached >= at)
            .unwrap()
            .0
    }
}

/// Decodes a chunked body.
fn dechunk(mut raw: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    loop {
        let line = raw.windows(2).position(|w| w == b"\r\n").unwrap();
        let size = std::str::from_utf8(&raw[..line]).unwrap();
        let size = usize::from_str_radix(size.split(';').next().unwrap().trim(), 16).unwrap();
        raw = &raw[line + 2..];
        if size == 0 {
            return body;
        }
        body.extend_from_slice(&raw[..size]);
        raw = &raw[size + 2..];
    }
}

/// Asserts that `/slow`'s Shell, with its fallback, arrived in a socket read
/// well before its boundary's content.
fn assert_streams(res: &Timed) {
    assert!(res.head.starts_with("HTTP/1.1 200"), "{}", res.head);
    assert_eq!(header(&res.head, "x-accel-buffering"), Some("no"));
    let shell = res.arrived("Loading slow…");
    let content = res.arrived("<p class=\"done\">slow</p>");
    assert!(
        content >= shell + SLOW,
        "the Shell arrived at {shell:?} and the content at {content:?}: buffered"
    );
    assert!(res.body.ends_with("</body></html>"), "{}", res.body);
}

#[test]
fn start_sends_the_shell_before_a_slow_boundary_finishes() {
    let server = Start::run(&fixture("streaming"));
    let res = Timed::get(server.port, "/slow");
    assert_streams(&res);
    assert!(!res.body.contains(&dev_script()), "{}", res.body);
}

#[test]
fn dev_streams_through_its_proxy_and_its_script_still_connects() {
    let dev = Dev::start(&fixture("streaming"));
    let res = Timed::get(dev.port, "/slow");
    assert_streams(&res);
    // The dev script comes with the end of the document, after the content.
    assert!(
        res.body
            .ends_with(&format!("{}</body></html>", dev_script())),
        "{}",
        res.body
    );
    let (head, _) = get(dev.port, CLIENT_PATH);
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    EventStream::open(dev.port, EVENTS_PATH);
}

/// Where headless Chrome is, if it's installed: `$CHROME`, then the usual
/// places.
fn chrome() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("CHROME") {
        return Some(path.into());
    }
    let mac = Path::new("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome");
    if mac.is_file() {
        return Some(mac.into());
    }
    [
        "google-chrome",
        "google-chrome-stable",
        "chromium",
        "chromium-browser",
    ]
    .into_iter()
    .find_map(|name| {
        let out = Command::new("which").arg(name).output().ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().into())
    })
}

/// A document with its scripts left out, parsed and printed the same way
/// whichever way its markup was written.
fn normalized(markup: &str) -> String {
    let mut markup = markup.to_owned();
    while let Some(start) = markup.find("<script") {
        let end = markup[start..].find("</script>").unwrap() + start + "</script>".len();
        markup.replace_range(start..end, "");
    }
    next_test::Document::parse(&markup).to_string()
}

/// Chrome's DOM for `path` once `server` has streamed it and every swap has
/// run, as headless Chrome dumps it.
fn browser_dom(chrome: &Path, profile: &Path, server: &Start, path: &str) -> String {
    let out = Command::new(chrome)
        .args([
            "--headless",
            "--disable-gpu",
            "--no-first-run",
            "--no-default-browser-check",
            "--virtual-time-budget=5000",
            "--dump-dom",
        ])
        .arg(format!("--user-data-dir={}", profile.display()))
        .arg(format!("http://127.0.0.1:{}{path}", server.port))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "chrome failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn a_browser_ends_up_with_the_document_test_app_sees() {
    let Some(chrome) = chrome() else {
        eprintln!("skipped: no Chrome found; set CHROME to run it");
        return;
    };
    let tmp = tempfile::tempdir().unwrap();

    // The final documents TestApp sees.
    let docs = tmp.path().join("docs");
    std::fs::create_dir(&docs).unwrap();
    let test = cargo(
        &fixture("streaming"),
        &["test", "--quiet", "--test", "dump"],
    )
    .env("NEXT_RS_DOC_OUT", &docs)
    .output()
    .unwrap();
    assert!(
        test.status.success(),
        "the fixture's dump test failed:\n{}",
        String::from_utf8_lossy(&test.stderr)
    );

    // What Chrome's DOM is once `start` has streamed each page: `/` with two
    // boundaries that finish out of order, `/nested` with an inner boundary
    // inlined in the outer one's chunk, and `/staged` with three nested
    // boundaries that each stream after the one around them, and
    // `/dashboard`, a slow page that streams in place of its Segment's
    // `loading.rs`.
    let server = Start::run(&fixture("streaming"));
    for (path, file, content) in [
        ("/", "index.html", "<p class=\"done\">first</p>"),
        ("/nested", "nested.html", "<p class=\"done\">inner</p>"),
        ("/staged", "staged.html", "<p class=\"done\">inner</p>"),
        (
            "/dashboard",
            "dashboard.html",
            "<p class=\"done\">dashboard</p>",
        ),
    ] {
        let expected = std::fs::read_to_string(docs.join(file)).unwrap();
        assert!(expected.contains(content), "{path}: {expected}");
        let dom = browser_dom(&chrome, &tmp.path().join("chrome"), &server, path);
        assert_eq!(normalized(&dom), normalized(&expected), "{path}");
    }
}

/// The final documents `TestApp` sees for `fixture`'s pages, as its `dump`
/// test saves them.
fn dumped_documents(fixture_dir: &Path, into: &Path) {
    std::fs::create_dir(into).unwrap();
    let test = cargo(fixture_dir, &["test", "--quiet", "--test", "dump"])
        .env("NEXT_RS_DOC_OUT", into)
        .output()
        .unwrap();
    assert!(
        test.status.success(),
        "the fixture's dump test failed:\n{}",
        String::from_utf8_lossy(&test.stderr)
    );
}

#[test]
fn a_browser_applies_late_outcomes_as_test_app_does() {
    let Some(chrome) = chrome() else {
        eprintln!("skipped: no Chrome found; set CHROME to run it");
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    let docs = tmp.path().join("docs");
    dumped_documents(&fixture("late"), &docs);

    // Each page holds its Shell for 10ms, and its outcome comes 40ms after
    // that: `/posts/draft`, a slow page under a `loading.rs` that returns
    // NotFound to the `not_found.rs` above it; `/widgets`, a widget that
    // fails to the `error.rs` above its Suspense boundary; `/scores/live`,
    // the same in a region that arrived in an earlier chunk; and `/crash`, a
    // failure no `error.rs` catches, which `global_error.rs` renders in
    // place of the body's contents.
    let server = Start::run(&fixture("late"));
    for (path, file, content) in [
        ("/posts/draft", "draft.html", "No such post."),
        ("/widgets", "widgets.html", "Widgets failed"),
        ("/scores/live", "live.html", "Live scores failed"),
        ("/crash", "crash.html", "global-error"),
    ] {
        let expected = std::fs::read_to_string(docs.join(file)).unwrap();
        assert!(expected.contains(content), "{path}: {expected}");
        let dom = browser_dom(&chrome, &tmp.path().join("chrome"), &server, path);
        assert_eq!(normalized(&dom), normalized(&expected), "{path}");
    }

    // `/away` redirects late: TestApp sees the meta refresh to the target's
    // encoded path, and the browser ends up on the target.
    let away = std::fs::read_to_string(docs.join("away.html")).unwrap();
    let target = "/hello/zo%C3%AB%20&%20co";
    assert_eq!(
        next_test::Document::parse(&away)
            .select("meta[http-equiv=refresh]")
            .attr("content"),
        Some(format!("0;url={target}").as_str()),
        "{away}"
    );
    let expected = std::fs::read_to_string(docs.join("hello.html")).unwrap();
    assert!(expected.contains("Hello, zoë &amp; co"), "{expected}");
    let dom = browser_dom(&chrome, &tmp.path().join("chrome"), &server, "/away");
    assert_eq!(normalized(&dom), normalized(&expected), "/away");
}

#[test]
fn a_browser_reveals_boundaries_that_finish_close_together_at_once() {
    let Some(chrome) = chrome() else {
        eprintln!("skipped: no Chrome found; set CHROME to run it");
        return;
    };
    let tmp = tempfile::tempdir().unwrap();

    // `/batched`: two boundaries finish 80ms apart, soon after the Shell,
    // and a third over a second later. The page records on `<html
    // data-reveals>` which boundaries' content is in the DOM each time some
    // appears.
    let server = Start::run(&fixture("streaming"));
    let dom = browser_dom(&chrome, &tmp.path().join("chrome"), &server, "/batched");
    let doc = next_test::Document::parse(&dom);
    assert_eq!(doc.select("p.done").len(), 3, "{dom}");
    assert_eq!(
        doc.select("html").attr("data-reveals"),
        Some("first second|first second third"),
        "the first two should appear together, and the third on its own"
    );
}
