//! Helpers for running the real `cargo next` binary against generated apps.

#![allow(dead_code, unused_imports)] // Each test file uses only some of these.

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{Ipv4Addr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::Duration;

pub use next_server::dev::{CLIENT_PATH, EVENTS_PATH};

/// The tag that loads the dev script, which every document `cargo next dev`
/// serves ends its `body` with.
pub fn dev_script() -> String {
    next_server::dev::script_tag("")
}

/// Generous, because the first run compiles hyper, tokio and the app.
pub const BUILD_TIMEOUT: Duration = Duration::from_secs(600);

pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// The folder of the workspace fixture app `name`, under `fixtures/`.
pub fn fixture(name: &str) -> PathBuf {
    repo_root().join("fixtures").join(name)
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
    let (head, body) = get_bytes(port, path);
    (head, String::from_utf8(body).expect("a UTF-8 body"))
}

/// [`get`] for a body that may not be text.
pub fn get_bytes(port: u16, path: &str) -> (String, Vec<u8>) {
    raw_get(port, path, "")
}

/// A raw HTTP/1.1 GET for a document, as a browser's navigation sends it
/// (`Accept: text/html`). Returns the head and the body.
pub fn get_document(port: u16, path: &str) -> (String, String) {
    let (head, body) = raw_get(
        port,
        path,
        "Accept: text/html,application/xhtml+xml,*/*;q=0.8\r\n",
    );
    (head, String::from_utf8(body).expect("a UTF-8 body"))
}

/// A GET with `headers` (each line ending in CRLF) added to the request.
fn raw_get(port: u16, path: &str, headers: &str) -> (String, Vec<u8>) {
    send(port, "GET", path, headers, b"")
}

/// A raw HTTP/1.1 POST of `body`, sent as `content_type`. Returns the head
/// and the body.
pub fn post(port: u16, path: &str, content_type: &str, body: &[u8]) -> (String, String) {
    let headers = format!("Content-Type: {content_type}\r\n");
    let (head, body) = send(port, "POST", path, &headers, body);
    (head, String::from_utf8(body).expect("a UTF-8 body"))
}

/// A raw HTTP/1.1 request: `method` on `path`, with `headers` (each line
/// ending in CRLF) and `body`. Returns the head and the body.
fn send(port: u16, method: &str, path: &str, headers: &str, body: &[u8]) -> (String, Vec<u8>) {
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    let length = if body.is_empty() {
        String::new()
    } else {
        format!("Content-Length: {}\r\n", body.len())
    };
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: localhost:{port}\r\n{headers}{length}Connection: close\r\n\r\n"
    )
    .unwrap();
    stream.write_all(body).unwrap();
    let mut response = Vec::new();
    stream.read_to_end(&mut response).unwrap();
    let end = response
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("a complete HTTP response");
    let head = String::from_utf8(response[..end].to_vec()).expect("a UTF-8 head");
    (head, response[end + 4..].to_vec())
}

/// The value of the header `name` in a response head, if it's there.
pub fn header<'a>(head: &'a str, name: &str) -> Option<&'a str> {
    head.lines().skip(1).find_map(|line| {
        let (key, value) = line.split_once(':')?;
        key.eq_ignore_ascii_case(name).then(|| value.trim())
    })
}

/// Writes the home page `cargo next new` generates into `app`, with `text`
/// in its heading.
pub fn write_home_page(app: &Path, text: &str) {
    std::fs::write(
        app.join("app/page.rs"),
        format!(
            "use next::{{View, rsx}};\n\n\
             pub fn page() -> impl View {{\n    rsx! {{ main {{ h1 {{ \"{text}\" }} }} }}\n}}\n"
        ),
    )
    .unwrap();
}

/// A 1×1 ICO, the bytes of a favicon.
pub const FAVICON: &[u8] = &[
    0, 0, 1, 0, 1, 0, 1, 1, 0, 0, 1, 0, 32, 0, 48, 0, 0, 0, 22, 0, 0, 0, 40, 0, 0, 0, 1, 0, 0, 0,
    2, 0, 0, 0, 1, 0, 32, 0, 0, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 255, 255, 0, 0, 0, 0,
];

/// Writes a favicon, `robots.txt` and a nested file into `app`'s `public/`.
pub fn add_public_files(app: &Path) {
    let public = app.join("public");
    std::fs::create_dir_all(public.join("images")).unwrap();
    std::fs::write(public.join("favicon.ico"), FAVICON).unwrap();
    std::fs::write(public.join("robots.txt"), "User-agent: *\n").unwrap();
    std::fs::write(
        public.join("images/logo.svg"),
        r#"<svg xmlns="http://www.w3.org/2000/svg"/>"#,
    )
    .unwrap();
}

/// Asserts that the server on `port` serves the files [`add_public_files`]
/// wrote, with their content types. `robots` is the expected `robots.txt`.
pub fn assert_serves_public_files(port: u16, robots: &str) {
    let (head, body) = get_bytes(port, "/favicon.ico");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert_eq!(
        header(&head, "content-type"),
        Some("image/x-icon"),
        "{head}"
    );
    assert_eq!(body, FAVICON);

    let (head, body) = get(port, "/robots.txt");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert_eq!(
        header(&head, "content-type"),
        Some("text/plain; charset=utf-8"),
        "{head}"
    );
    assert_eq!(body, robots);

    let (head, body) = get(port, "/images/logo.svg");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert_eq!(
        header(&head, "content-type"),
        Some("image/svg+xml"),
        "{head}"
    );
    assert_eq!(body, r#"<svg xmlns="http://www.w3.org/2000/svg"/>"#);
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

/// What `cargo next build` prints when it builds, and so what `start` prints
/// when it has to build first.
pub const BUILDING: &str = "Creating an optimized production build";

/// Holds the lock on the hyper output folder (`target/cli-tests/next/hyper`),
/// which every app built or started by a test shares: `cargo next build`
/// replaces it, and `cargo next start` runs the server in it. A test that
/// builds or starts an app holds this for as long as it uses the folder, so
/// tests running at the same time, in this binary or another, take turns.
/// [`Start`] takes one itself; a test that also runs `cargo next build` takes
/// one around both. Taking it again on a thread that holds it is free.
pub struct HyperOutputLock {
    /// Not `Send`: the count of holders is per thread.
    _not_send: std::marker::PhantomData<*const ()>,
}

thread_local! {
    /// The locked file and how many [`HyperOutputLock`]s hold it.
    static HYPER_OUTPUT_LOCK: std::cell::RefCell<Option<(std::fs::File, usize)>> =
        const { std::cell::RefCell::new(None) };
}

impl HyperOutputLock {
    /// Waits for the lock.
    pub fn acquire() -> Self {
        HYPER_OUTPUT_LOCK.with_borrow_mut(|held| match held {
            Some((_, holders)) => *holders += 1,
            None => {
                std::fs::create_dir_all(target_dir()).unwrap();
                let file = std::fs::File::create(target_dir().join("next-hyper.lock")).unwrap();
                file.lock().unwrap();
                *held = Some((file, 1));
            }
        });
        Self {
            _not_send: std::marker::PhantomData,
        }
    }
}

impl Drop for HyperOutputLock {
    fn drop(&mut self) {
        HYPER_OUTPUT_LOCK.with_borrow_mut(|held| {
            if let Some((_, holders)) = held {
                *holders -= 1;
                if *holders == 0 {
                    // Closing the file releases the lock.
                    *held = None;
                }
            }
        });
    }
}

/// A running `cargo next start`.
pub struct Start {
    child: Option<Child>,
    stderr: Option<JoinHandle<String>>,
    pub port: u16,
    /// Every line the server prints to stdout, as it prints it.
    pub stdout: mpsc::Receiver<String>,
    _lock: HyperOutputLock,
}

impl Start {
    /// Runs `cargo next start` in `app` and waits until it serves.
    pub fn run(app: &Path) -> Self {
        Self::run_with_env(app, &[])
    }

    /// [`Start::run`] with the extra environment variables `env`.
    pub fn run_with_env(app: &Path, env: &[(&str, &str)]) -> Self {
        Self::spawn(app, &[], env)
    }

    /// [`Start::run`] with the extra arguments `args`.
    pub fn run_with_args(app: &Path, args: &[&str]) -> Self {
        Self::spawn(app, args, &[])
    }

    fn spawn(app: &Path, args: &[&str], env: &[(&str, &str)]) -> Self {
        let lock = HyperOutputLock::acquire();
        let port = free_port();
        let mut child = cargo_next(app, &["start", "--port", &port.to_string()])
            .args(args)
            .envs(env.iter().copied())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let stdout = child.stdout.take().unwrap();
        let mut stderr = child.stderr.take().unwrap();
        let stderr = std::thread::spawn(move || {
            let mut text = String::new();
            let _ = stderr.read_to_string(&mut text);
            text
        });
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                println!("start: {line}");
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let mut start = Self {
            child: Some(child),
            stderr: Some(stderr),
            port,
            stdout: rx,
            _lock: lock,
        };
        if start.try_wait_for_line(|l| l.contains("Local:")).is_none() {
            let (status, stderr) = start.stop();
            panic!("cargo next start never reported its URL ({status}):\n{stderr}");
        }
        start
    }

    /// Waits for a stdout line that matches, skipping the ones before it.
    pub fn wait_for_line(&self, matches: impl Fn(&str) -> bool) -> String {
        self.try_wait_for_line(matches)
            .expect("cargo next start stopped printing")
    }

    /// The next stdout line, which must come soon.
    pub fn next_line(&self) -> String {
        self.stdout
            .recv_timeout(Duration::from_secs(10))
            .expect("no line came")
    }

    fn try_wait_for_line(&self, matches: impl Fn(&str) -> bool) -> Option<String> {
        loop {
            let line = self.stdout.recv_timeout(BUILD_TIMEOUT).ok()?;
            if matches(&line) {
                return Some(line);
            }
        }
    }

    /// Stops the server with SIGTERM, as a process manager would, and
    /// returns its exit status and everything it wrote to stderr.
    pub fn stop(&mut self) -> (ExitStatus, String) {
        let mut child = self.child.take().expect("not stopped yet");
        kill(child.id(), "TERM");
        let status = child.wait().unwrap();
        let stderr = self.stderr.take().unwrap().join().unwrap();
        (status, stderr)
    }
}

impl Drop for Start {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// `cargo next dev` running in an app's folder. Dropping it stops it the way
/// Ctrl-C does.
pub struct Dev {
    child: Child,
    pub port: u16,
    /// The banner's line that says where it listens.
    pub local: String,
    /// Every line `cargo next dev` prints to stdout, as it prints it.
    pub stdout: mpsc::Receiver<String>,
}

impl Dev {
    /// Starts `cargo next dev` in `app` and waits until its first build
    /// serves.
    pub fn start(app: &Path) -> Self {
        let dev = Self::launch(app);
        dev.wait_for_line(|l| l.contains("Ready in"));
        dev
    }

    /// Starts `cargo next dev` in `app` and returns once it listens, while
    /// its first build may still be running.
    pub fn launch(app: &Path) -> Self {
        Self::launch_with_env(app, &[])
    }

    /// [`Dev::launch`] with the extra environment variables `env`.
    pub fn launch_with_env(app: &Path, env: &[(&str, &str)]) -> Self {
        let port = free_port();
        Self::spawn(app, &["--port", &port.to_string()], env, port)
    }

    /// Starts `cargo next dev <args>` in `app`, which must listen on `port`,
    /// and returns once it says where.
    pub fn launch_with_args(app: &Path, args: &[&str], port: u16) -> Self {
        Self::spawn(app, args, &[], port)
    }

    fn spawn(app: &Path, args: &[&str], env: &[(&str, &str)], port: u16) -> Self {
        let mut child = cargo_next(app, &["dev"])
            .args(args)
            .envs(env.iter().copied())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let stdout = child.stdout.take().unwrap();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                println!("dev: {line}");
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let mut dev = Dev {
            child,
            port,
            local: String::new(),
            stdout: rx,
        };
        dev.local = dev.wait_for_line(|l| l.contains("Local:"));
        dev
    }

    /// Waits for a stdout line that matches, skipping the ones before it.
    pub fn wait_for_line(&self, matches: impl Fn(&str) -> bool) -> String {
        loop {
            let line = self
                .stdout
                .recv_timeout(BUILD_TIMEOUT)
                .expect("cargo next dev stopped printing");
            if matches(&line) {
                return line;
            }
        }
    }

    /// The next stdout line, which must come soon.
    pub fn next_line(&self) -> String {
        self.stdout
            .recv_timeout(Duration::from_secs(10))
            .expect("no line came")
    }
}

impl Drop for Dev {
    fn drop(&mut self) {
        let _ = Command::new("kill")
            .arg("-INT")
            .arg(self.child.id().to_string())
            .status();
        let _ = self.child.wait();
    }
}

/// A connection to an SSE endpoint. Each event's lines arrive on `events`
/// as one string; comments are dropped.
pub struct EventStream {
    pub events: mpsc::Receiver<String>,
}

impl EventStream {
    /// GETs `path` and waits for the response head, so events sent from now
    /// on are seen.
    pub fn open(port: u16, path: &str) -> Self {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        write!(
            stream,
            "GET {path} HTTP/1.1\r\nHost: localhost:{port}\r\nAccept: text/event-stream\r\n\r\n"
        )
        .unwrap();
        let mut reader = BufReader::new(stream);
        let mut head = String::new();
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            if line == "\r\n" || line.is_empty() {
                break;
            }
            head.push_str(&line);
        }
        assert!(head.starts_with("HTTP/1.1 200"), "{head}");
        assert!(
            head.to_ascii_lowercase()
                .contains("content-type: text/event-stream"),
            "{head}"
        );
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            // The body is chunked: chunk-size lines are hex numbers, and
            // event fields always contain a colon.
            let mut event = String::new();
            for line in reader.lines() {
                let Ok(line) = line else { break };
                let line = line.trim_end_matches('\r');
                if line.is_empty() {
                    if !event.is_empty() && tx.send(std::mem::take(&mut event)).is_err() {
                        break;
                    }
                } else if line.starts_with(':') || !line.contains(':') {
                    continue;
                } else {
                    event.push_str(line);
                    event.push('\n');
                }
            }
        });
        EventStream { events: rx }
    }

    /// Waits for the next event.
    pub fn next(&self) -> String {
        self.events
            .recv_timeout(BUILD_TIMEOUT)
            .expect("no event arrived")
    }
}

/// Where headless Chrome is, if it's installed: `$CHROME`, then the usual
/// places.
pub fn chrome() -> Option<PathBuf> {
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

/// Chrome's DOM for `path` once `server` has streamed it and every swap has
/// run, as headless Chrome dumps it.
pub fn browser_dom(chrome: &Path, profile: &Path, server: &Start, path: &str) -> String {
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
