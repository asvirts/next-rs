//! `cargo next dev`: build the dev server, run it as a child process, proxy
//! the app's port to it, and rebuild and restart it as the app's files change.
//!
//! The proxy owns the port the browser talks to, so the child can be rebuilt
//! and restarted behind it while requests wait. The child runs with the
//! app's development `.env` files loaded, and a change to one of them
//! restarts it without a rebuild. Open tabs load a small dev
//! script that listens for reload events on an SSE stream the proxy serves.
//! The child reads `public/` on every request, so a change there only
//! reloads the tabs. A change to `next.toml` rebuilds, since build.rs
//! compiles its values in; `[dev]` only takes effect on a restart. A
//! `next.toml` or a `public/` created while `dev` runs is watched from then
//! on, and rebuilds, so build.rs reads it. The dev script and its stream
//! live under the app's `base_path`, as everything the app serves does.

use std::collections::VecDeque;
use std::convert::Infallible;
use std::net::{Ipv4Addr, SocketAddr, ToSocketAddrs as _};
use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, anyhow, bail};
use bytes::Bytes;
use http::{Request, Response, StatusCode, header};
use http_body_util::channel::Channel;
use http_body_util::combinators::BoxBody;
use http_body_util::{BodyExt as _, Full};
use hyper::body::Incoming;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::{TokioExecutor, TokioIo};
use notify::event::ModifyKind;
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher as _};
use tokio::io::{AsyncBufReadExt as _, AsyncRead, BufReader};
use tokio::net::TcpListener;
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::{broadcast, mpsc, watch};
use tokio::task::JoinHandle;

use next_config::Dev;
use next_server::dev::{CLIENT_PATH, EVENTS_PATH};

use crate::env::{self, Mode};
use crate::overlay::{Crash, Overlay};
use crate::process::terminate;
use crate::project::{Entry, Project};

type BoxError = Box<dyn std::error::Error + Send + Sync>;
type ProxyBody = BoxBody<Bytes, BoxError>;
type HttpClient = Client<HttpConnector, Full<Bytes>>;

/// How long a freshly started child server has to start accepting
/// connections.
const STARTUP_TIMEOUT: Duration = Duration::from_secs(30);

/// How long the files must stay unchanged before a rebuild starts, so that a
/// burst of saves (an editor's write-and-rename, a formatter, "save all")
/// makes one rebuild.
const DEBOUNCE: Duration = Duration::from_millis(100);

/// How long a stopped child server has to finish its open requests and exit
/// before it is killed: a little longer than next-hyper's `DRAIN_TIMEOUT`,
/// after which the server exits by itself.
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(11);

/// How many of a child server's last output lines the overlay shows when it
/// crashes.
const OUTPUT_LINES: usize = 50;

/// How long a crashed child server's output has to drain into the overlay.
const OUTPUT_DRAIN_TIMEOUT: Duration = Duration::from_secs(1);

/// The dev script, served at [`CLIENT_PATH`] under `base_path`: reload the
/// page when the app has been rebuilt.
fn client_script(base_path: &str) -> String {
    let events = format!("{base_path}{EVENTS_PATH}");
    format!(
        "// cargo next dev: reload the page when the app has been rebuilt.\n\
         new EventSource({events:?}).addEventListener(\"reload\", () => location.reload());\n"
    )
}

/// Runs the dev server on `host` and `port`, or on `[dev] host` and
/// `[dev] port` from next.toml where they're `None`.
pub fn run(host: Option<String>, port: Option<u16>) -> Result<()> {
    let project = Project::discover()?;
    // A mistake in next.toml fails at once, before anything compiles. Once
    // `dev` is up, a later one shows in the overlay as a build error does.
    let config = next_config::load(&project.dir)?;
    let dev = config.dev;
    let host = host.unwrap_or_else(|| dev.host.clone());
    let addr = bind_address(&host, port.unwrap_or(dev.port))?;
    let base_path = config.base_path.unwrap_or_default();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(serve(project, dev, base_path, addr))
}

/// The address to listen on for `host`, an IP address or a name such as
/// `localhost` to look up. An IPv4 address when the name has one, so that
/// `localhost` is 127.0.0.1 wherever it also names `::1`.
fn bind_address(host: &str, port: u16) -> Result<SocketAddr> {
    let addrs: Vec<SocketAddr> = (host, port)
        .to_socket_addrs()
        .map(Iterator::collect)
        .unwrap_or_default();
    addrs
        .iter()
        .find(|addr| addr.is_ipv4())
        .or(addrs.first())
        .copied()
        .ok_or_else(|| {
            anyhow!(
                "couldn't find the host `{host}` to listen on; pass another with -H, or set \
                 `[dev] host` in next.toml"
            )
        })
}

/// Listens on `addr` first, so the browser can connect at once, then builds
/// and starts the server behind the proxy. Requests wait for the first
/// build, and a failure shows in the overlay as any later one does, so `dev`
/// stays up until it's stopped.
async fn serve(project: Project, dev: Dev, base_path: String, addr: SocketAddr) -> Result<()> {
    let port = addr.port();
    let listener = TcpListener::bind(addr).await.map_err(|e| match e.kind() {
        std::io::ErrorKind::AddrInUse => {
            anyhow!(
                "port {port} is already in use; pass another with --port, or set `[dev] port` \
                 in next.toml"
            )
        }
        _ => anyhow!("couldn't listen on {addr}: {e}"),
    })?;
    // Watch before the first build, so that a save during it isn't missed.
    let (changes_tx, changes) = mpsc::unbounded_channel();
    let watcher = watch_sources(&project, changes_tx)?;
    print_banner(&project, addr)?;

    let (state_tx, state) = watch::channel(State::Building);
    let (reloads, _) = broadcast::channel(16);
    let (base_path_tx, base_path) = watch::channel(base_path);
    let proxy = Proxy {
        client: Client::builder(TokioExecutor::new()).build_http(),
        state,
        reloads: reloads.clone(),
        base_path,
    };
    let supervisor = Supervisor {
        project,
        watcher,
        public_watched: false,
        dev: dev.clone(),
        seen_dev: dev,
        exe: None,
        server: None,
        changes,
        state: state_tx,
        reloads,
        base_path: base_path_tx,
    };
    tokio::select! {
        () = proxy.run(listener) => Ok(()),
        result = supervisor.run() => result,
        _ = tokio::signal::ctrl_c() => Ok(()),
    }
}

/// Says where the dev server is, and which `.env` files it loaded.
fn print_banner(project: &Project, addr: SocketAddr) -> Result<()> {
    println!(
        "  ▲ next.rs {} (dev)\n{}",
        env!("CARGO_PKG_VERSION"),
        next_hyper::address_lines(addr)
    );
    let loaded = env::load(&project.dir, Mode::Development)?;
    if let Some(line) = next_server::env_files::banner_line(&loaded.files) {
        println!("{line}");
    }
    println!();
    Ok(())
}

/// A change to a file `cargo next dev` watches, ordered by how much it needs
/// redone: a burst of changes does what its greatest one needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Change {
    /// A file under `public/`, which the server reads on every request: open
    /// tabs only need a reload.
    Public,
    /// A development `.env` file: the server must be restarted.
    Env,
    /// A file the Server build reads: the server must be rebuilt.
    Sources,
}

/// Watches the files the Server build reads (the app's sources, its build.rs,
/// its Cargo.toml and its `next.toml`), its development `.env` files and the
/// creation of its `public/` folder, and sends each change. The folder's
/// contents are watched once it exists: see [`Supervisor::notice_public`].
fn watch_sources(
    project: &Project,
    changes: mpsc::UnboundedSender<Change>,
) -> Result<RecommendedWatcher> {
    let dir = &project.dir;
    let public = dir.join("public");
    let app = dir.join("app");
    let source_dirs = [dir.join("src"), app.clone()];
    let files = vec![
        dir.join("Cargo.toml"),
        dir.join("build.rs"),
        dir.join(next_config::FILE_NAME),
        dir.join("middleware.rs"),
        dir.join("instrumentation.rs"),
    ];
    let env_files: Vec<PathBuf> = Mode::Development
        .env_files()
        .iter()
        .map(|name| dir.join(name))
        .collect();
    let watched = (source_dirs.clone(), files, env_files, public.clone());
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
        let Ok(event) = event else { return };
        if matches!(event.kind, EventKind::Access(_)) {
            return;
        }
        let (dirs, files, env_files, public) = &watched;
        let paths = &event.paths;
        // `cargo next` dating `app/` itself, so build.rs reruns, isn't an
        // edit (see `Project::notice_new_inputs`). Linux reports setting only
        // the modification time as a write (`IN_MODIFY`), not as a metadata
        // change, so this goes by the path: an edit inside `app/` comes with
        // the edited file's own path. Renaming `app/` still counts.
        if matches!(event.kind, EventKind::Modify(kind) if !matches!(kind, ModifyKind::Name(_)))
            && paths.iter().all(|p| *p == app)
        {
            return;
        }
        let change = if paths
            .iter()
            .any(|p| files.contains(p) || dirs.iter().any(|d| p.starts_with(d)))
        {
            Change::Sources
        } else if paths.iter().any(|p| env_files.contains(p)) {
            Change::Env
        } else if paths.iter().any(|p| p.starts_with(public)) {
            Change::Public
        } else {
            return;
        };
        let _ = changes.send(change);
    })
    .context("couldn't watch the app's files")?;
    // The app's folder itself only for its top-level files: watching it
    // recursively would also watch `target/`.
    watcher
        .watch(dir, RecursiveMode::NonRecursive)
        .with_context(|| format!("couldn't watch {}", dir.display()))?;
    for source in source_dirs.iter().filter(|d| d.is_dir()) {
        watcher
            .watch(source, RecursiveMode::Recursive)
            .with_context(|| format!("couldn't watch {}", source.display()))?;
    }
    Ok(watcher)
}

/// What the proxy forwards requests to.
#[derive(Clone, Debug, PartialEq)]
enum State {
    /// A rebuild is in progress: requests wait for its server.
    Building,
    /// The child server is listening on this port.
    Ready(u16),
    /// The last build failed or its server crashed: documents get this
    /// overlay until a later build succeeds.
    Failed(Arc<Overlay>),
}

/// A running child server.
struct Server {
    child: Child,
    port: u16,
    /// Held for as long as the server runs: the child exits when it closes.
    /// `Child::wait` would otherwise close it before waiting.
    _stdin: Option<ChildStdin>,
    /// The end of what it printed, for the overlay if it crashes.
    output: OutputTail,
    /// The tasks copying its stdout and stderr to ours.
    tees: Vec<JoinHandle<()>>,
}

impl Server {
    /// Starts `exe` on a free port, with the app's development `.env` files
    /// loaded, and waits until it accepts connections. If it exits first,
    /// the error is a [`Crash`].
    async fn start(project: &Project, exe: &Path) -> Result<Self> {
        let port = free_port()?;
        let mut cmd = Command::new(exe);
        cmd.envs(env::load(&project.dir, Mode::Development)?.vars);
        cmd.args([
            "--host",
            "127.0.0.1",
            "--port",
            &port.to_string(),
            "--watch-stdin",
        ])
        .current_dir(&project.dir)
        // The child exits when this pipe closes, so it never outlives us.
        .stdin(Stdio::piped())
        // Copied to ours, and the end kept for the overlay.
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
        // Its own process group, so a Ctrl-C in the terminal reaches only
        // `cargo next dev`, which then stops the child itself.
        #[cfg(unix)]
        cmd.process_group(0);
        let mut child = cmd
            .spawn()
            .with_context(|| format!("couldn't start {}", exe.display()))?;
        let output = OutputTail::default();
        let tees = [
            child
                .stdout
                .take()
                .map(|out| tee(out, output.clone(), false)),
            child
                .stderr
                .take()
                .map(|err| tee(err, output.clone(), true)),
        ]
        .into_iter()
        .flatten()
        .collect();
        let mut server = Self {
            _stdin: child.stdin.take(),
            child,
            port,
            output,
            tees,
        };
        server.wait_until_ready().await?;
        Ok(server)
    }

    async fn wait_until_ready(&mut self) -> Result<()> {
        let start = Instant::now();
        loop {
            if let Some(status) = self.child.try_wait()? {
                return Err(self.crash(status, true).await.into());
            }
            if tokio::net::TcpStream::connect((Ipv4Addr::LOCALHOST, self.port))
                .await
                .is_ok()
            {
                return Ok(());
            }
            if start.elapsed() > STARTUP_TIMEOUT {
                bail!("the dev server didn't start listening within {STARTUP_TIMEOUT:?}");
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    }

    /// Describes this server's exit with `status`, once the rest of its
    /// output has arrived.
    async fn crash(&mut self, status: ExitStatus, during_startup: bool) -> Crash {
        for tee in self.tees.drain(..) {
            let _ = tokio::time::timeout(OUTPUT_DRAIN_TIMEOUT, tee).await;
        }
        Crash {
            status,
            during_startup,
            output: self.output.text(),
        }
    }

    /// Asks the server to shut down (SIGTERM), so that open requests finish,
    /// and kills it if it hasn't exited in time.
    async fn stop(mut self) {
        if terminate(self.child.id(), false)
            && tokio::time::timeout(SHUTDOWN_TIMEOUT, self.child.wait())
                .await
                .is_ok()
        {
            return;
        }
        let _ = self.child.kill().await;
    }
}

fn free_port() -> Result<u16> {
    let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .context("couldn't find a free port")?;
    Ok(listener.local_addr()?.port())
}

/// The last [`OUTPUT_LINES`] lines a child server printed.
#[derive(Clone, Default)]
struct OutputTail(Arc<Mutex<VecDeque<String>>>);

impl OutputTail {
    fn push(&self, line: String) {
        let mut lines = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if lines.len() == OUTPUT_LINES {
            lines.pop_front();
        }
        lines.push_back(line);
    }

    fn text(&self) -> String {
        let lines = self.0.lock().unwrap_or_else(|e| e.into_inner());
        lines.iter().map(|line| format!("{line}\n")).collect()
    }
}

/// Copies a child server's output stream to ours, line by line, keeping the
/// end of it in `tail`.
fn tee(
    stream: impl AsyncRead + Unpin + Send + 'static,
    tail: OutputTail,
    stderr: bool,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut lines = BufReader::new(stream).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            if stderr {
                eprintln!("{line}");
            } else {
                println!("{line}");
            }
            tail.push(line);
        }
    })
}

/// Builds and starts the child server, then rebuilds and restarts it as the
/// app's files change.
struct Supervisor {
    project: Project,
    /// Watches the app's files, and `public/` too while it exists.
    watcher: RecommendedWatcher,
    /// Whether `watcher` watches what's in `public/`.
    public_watched: bool,
    /// The `[dev]` options this `cargo next dev` started with.
    dev: Dev,
    /// The `[dev]` options next.toml held at the last build, so that a
    /// change to them is reported once.
    seen_dev: Dev,
    /// The server binary of the latest build; `None` when that build failed.
    exe: Option<PathBuf>,
    server: Option<Server>,
    changes: mpsc::UnboundedReceiver<Change>,
    state: watch::Sender<State>,
    reloads: broadcast::Sender<()>,
    /// next.toml's `base_path` at the last build, which the proxy serves
    /// the dev script and its stream under.
    base_path: watch::Sender<String>,
}

impl Supervisor {
    async fn run(mut self) -> Result<()> {
        let start = Instant::now();
        if self.rebuild().await? {
            println!("  ✓ Ready in {:.1}s", start.elapsed().as_secs_f64());
        }
        loop {
            tokio::select! {
                change = self.changes.recv() => {
                    let Some(change) = change else {
                        bail!("the file watcher stopped");
                    };
                    // A source change rebuilds, which settles the burst
                    // itself; otherwise the burst's greatest change decides.
                    let mut change = match change {
                        Change::Sources => change,
                        _ => self.settle(change).await?,
                    };
                    // A new `public/` is read by build.rs, which checks the
                    // pages against it.
                    if change == Change::Public && self.notice_public()? {
                        change = Change::Sources;
                    }
                    match change {
                        Change::Sources => {
                            let start = Instant::now();
                            if self.rebuild().await? {
                                println!("  ✓ Compiled in {:.1}s", start.elapsed().as_secs_f64());
                            }
                        }
                        Change::Env => self.restart().await?,
                        Change::Public => self.reload_public(),
                    }
                }
                status = server_exit(&mut self.server) => {
                    if let Some(mut server) = self.server.take() {
                        let crash = server.crash(status, false).await;
                        self.fail(crash.into());
                    }
                }
            }
        }
    }

    /// Builds, starting over whenever a source changes mid-build, then swaps
    /// the server and reloads open tabs. Returns whether the new server
    /// started; a failure shows in the overlay.
    async fn rebuild(&mut self) -> Result<bool> {
        self.state.send_replace(State::Building);
        let exe = loop {
            self.settle(Change::Sources).await?;
            if let Err(e) = self.check_config() {
                self.exe = None;
                if let Some(old) = self.server.take() {
                    old.stop().await;
                }
                self.fail(e);
                return Ok(false);
            }
            println!("  ○ Compiling...");
            self.notice_public()?;
            self.project.notice_new_inputs()?;
            let entry = self.project.write_entry(Entry::HyperDev)?;
            let mut build = self.project.spawn_build(Entry::HyperDev, &entry)?;
            let outcome = {
                let finish = build.finish();
                tokio::pin!(finish);
                loop {
                    tokio::select! {
                        result = &mut finish => break Some(result),
                        change = self.changes.recv() => match change {
                            Some(Change::Sources) => break None,
                            // A `public/` that appeared or went away after
                            // this build read the app's files.
                            Some(Change::Public) if self.notice_public()? => break None,
                            // The server this build starts reads the `.env`
                            // files and `public/` afresh, and its reload
                            // covers both.
                            Some(Change::Env | Change::Public) => {}
                            None => bail!("the file watcher stopped"),
                        },
                    }
                }
            };
            match outcome {
                Some(Ok(exe)) => break exe,
                Some(Err(e)) => {
                    self.exe = None;
                    // The overlay replaces the last good server, so open
                    // tabs don't keep showing what the code no longer says.
                    if let Some(old) = self.server.take() {
                        old.stop().await;
                    }
                    self.fail(e);
                    return Ok(false);
                }
                None => {
                    build.cancel().await;
                    println!("  ○ A file changed; restarting the build");
                }
            }
        };

        self.exe = Some(exe.clone());
        Ok(self.swap_server(&exe).await)
    }

    /// Reads next.toml again before a build, so a mistake in it shows
    /// without waiting for build.rs, and says when `[dev]` changed, since
    /// its options only take effect on a restart. A new `base_path` moves
    /// the dev script and its stream along with the app.
    fn check_config(&mut self) -> Result<()> {
        let config = next_config::load(&self.project.dir)?;
        self.base_path
            .send_replace(config.base_path.unwrap_or_default());
        let dev = config.dev;
        if dev != self.seen_dev {
            if dev != self.dev {
                println!(
                    "  ⚠ [dev] in next.toml changed; restart `cargo next dev` for it to take \
                     effect"
                );
            }
            self.seen_dev = dev;
        }
        Ok(())
    }

    /// Watches what's in `public/` once it exists, and stops when it's gone.
    /// Returns whether it appeared or went away since the last call.
    fn notice_public(&mut self) -> Result<bool> {
        let public = self.project.dir.join("public");
        let exists = public.is_dir();
        if exists == self.public_watched {
            return Ok(false);
        }
        if exists {
            self.watcher
                .watch(&public, RecursiveMode::Recursive)
                .with_context(|| format!("couldn't watch {}", public.display()))?;
        } else {
            // The watch may have ended with the folder.
            let _ = self.watcher.unwatch(&public);
        }
        self.public_watched = exists;
        Ok(true)
    }

    /// Restarts the server without a build, so it reads the `.env` files
    /// again, then reloads open tabs.
    async fn restart(&mut self) -> Result<()> {
        let files = env::load(&self.project.dir, Mode::Development)
            .map(|loaded| loaded.files.join(", "))
            .unwrap_or_default();
        println!("  ○ Reload env: {files}");
        let Some(exe) = self.exe.clone() else {
            // The next successful build starts a server that reads them.
            println!("  ○ The last build failed; waiting for a change");
            return Ok(());
        };
        self.state.send_replace(State::Building);
        let start = Instant::now();
        if self.swap_server(&exe).await {
            println!("  ✓ Restarted in {:.1}s", start.elapsed().as_secs_f64());
        }
        Ok(())
    }

    /// Stops the running server, starts `exe` in its place and reloads open
    /// tabs. Returns whether the new server started.
    async fn swap_server(&mut self, exe: &Path) -> bool {
        if let Some(old) = self.server.take() {
            old.stop().await;
        }
        match Server::start(&self.project, exe).await {
            Ok(server) => {
                self.state.send_replace(State::Ready(server.port));
                self.server = Some(server);
                self.reload_tabs();
                true
            }
            Err(e) => {
                self.fail(e);
                false
            }
        }
    }

    /// Shows `error` in the overlay, and reloads open tabs so they show it,
    /// until a change fixes it.
    fn fail(&mut self, error: anyhow::Error) {
        eprintln!("error: {error:#}; waiting for a change");
        let overlay = Overlay::new(&error, &self.project.dir);
        self.state.send_replace(State::Failed(Arc::new(overlay)));
        self.reload_tabs();
    }

    /// Reloads open tabs after a `public/` change: the server reads the
    /// folder on every request, so it needs no restart.
    fn reload_public(&mut self) {
        self.reload_tabs();
        println!("  ✓ Reloaded after a change in public/");
    }

    /// Tells every open tab to reload.
    fn reload_tabs(&self) {
        // No open tabs is fine.
        let _ = self.reloads.send(());
    }

    /// Waits until no change has arrived for [`DEBOUNCE`], and returns the
    /// greatest of `first` and the changes that arrived in that time.
    async fn settle(&mut self, first: Change) -> Result<Change> {
        let mut greatest = first;
        loop {
            match tokio::time::timeout(DEBOUNCE, self.changes.recv()).await {
                Ok(Some(change)) => greatest = greatest.max(change),
                Ok(None) => bail!("the file watcher stopped"),
                Err(_) => return Ok(greatest),
            }
        }
    }
}

/// Resolves when the running server exits; never, when there is none.
async fn server_exit(server: &mut Option<Server>) -> ExitStatus {
    match server {
        Some(server) => match server.child.wait().await {
            Ok(status) => status,
            Err(_) => std::future::pending().await,
        },
        None => std::future::pending().await,
    }
}

#[derive(Clone)]
struct Proxy {
    client: HttpClient,
    state: watch::Receiver<State>,
    reloads: broadcast::Sender<()>,
    /// The app's `base_path`, which the dev script and its stream live
    /// under.
    base_path: watch::Receiver<String>,
}

impl Proxy {
    async fn run(self, listener: TcpListener) {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                continue;
            };
            let proxy = self.clone();
            tokio::spawn(async move {
                let service = service_fn(move |req| proxy.clone().handle(req));
                let _ = http1::Builder::new()
                    .serve_connection(TokioIo::new(stream), service)
                    .await;
            });
        }
    }

    async fn handle(self, req: Request<Incoming>) -> Result<Response<ProxyBody>, Infallible> {
        let base_path = self.base_path.borrow().clone();
        Ok(match req.uri().path().strip_prefix(base_path.as_str()) {
            Some(CLIENT_PATH) => uncached_response(
                StatusCode::OK,
                client_script(&base_path),
                "text/javascript; charset=utf-8",
            ),
            Some(EVENTS_PATH) => self.events(),
            _ => self.forward(req, &base_path).await,
        })
    }

    /// The SSE stream: one `reload` event each time a rebuilt server is ready.
    fn events(&self) -> Response<ProxyBody> {
        // Subscribe now, so every rebuild after this response is seen.
        let mut reloads = self.reloads.subscribe();
        let (mut tx, body) = Channel::<Bytes, BoxError>::new(1);
        tokio::spawn(async move {
            // A comment first, so the client sees the stream open.
            if tx
                .send_data(Bytes::from_static(b": connected\n\n"))
                .await
                .is_err()
            {
                return;
            }
            loop {
                match reloads.recv().await {
                    Ok(()) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                    Err(broadcast::error::RecvError::Closed) => return,
                }
                // An event with no data is never dispatched, so send some.
                let event = Bytes::from_static(b"event: reload\ndata: {}\n\n");
                if tx.send_data(event).await.is_err() {
                    return;
                }
            }
        });
        Response::builder()
            .header(header::CONTENT_TYPE, "text/event-stream")
            .header(header::CACHE_CONTROL, "no-cache")
            .body(body.boxed())
            .expect("static response parts are valid")
    }

    /// Forwards a request to the child server, waiting for it while a
    /// rebuild is in progress.
    async fn forward(&self, req: Request<Incoming>, base_path: &str) -> Response<ProxyBody> {
        let document = is_document_request(&req);
        let (parts, body) = req.into_parts();
        // Buffered, so that the request can be sent again to a new server.
        let body = match body.collect().await {
            Ok(body) => body.to_bytes(),
            Err(e) => {
                return error_response(
                    StatusCode::BAD_REQUEST,
                    &format!("couldn't read the request: {e}"),
                );
            }
        };
        let path = parts.uri.path_and_query().map_or("/", |p| p.as_str());
        let mut state = self.state.clone();
        loop {
            let port = match state.wait_for(|s| *s != State::Building).await {
                Ok(s) => match &*s {
                    State::Ready(port) => *port,
                    State::Failed(overlay) => {
                        return overlay_response(overlay, document, base_path);
                    }
                    State::Building => unreachable!("waited for a server"),
                },
                Err(_) => {
                    return error_response(StatusCode::BAD_GATEWAY, "the dev server stopped");
                }
            };
            let Ok(uri) = format!("http://127.0.0.1:{port}{path}").parse() else {
                return error_response(StatusCode::BAD_REQUEST, "invalid request path");
            };
            let mut req = Request::new(Full::new(body.clone()));
            *req.method_mut() = parts.method.clone();
            *req.uri_mut() = uri;
            *req.headers_mut() = parts.headers.clone();
            match self.client.request(req).await {
                Ok(res) => return res.map(|body| body.map_err(Into::into).boxed()),
                // The server was stopped for a rebuild after this request
                // picked it: send it to the next one.
                Err(_) if *state.borrow() != State::Ready(port) => continue,
                Err(e) => {
                    return error_response(
                        StatusCode::BAD_GATEWAY,
                        &format!("the dev server didn't answer: {e}"),
                    );
                }
            }
        }
    }
}

fn full_response(status: StatusCode, body: impl Into<Bytes>) -> Response<ProxyBody> {
    let body = Full::new(body.into())
        .map_err(|never| match never {})
        .boxed();
    let mut res = Response::new(body);
    *res.status_mut() = status;
    res
}

/// Whether `req` is a browser loading a document (a navigation), rather
/// than a script, an image or a `fetch`.
fn is_document_request<B>(req: &Request<B>) -> bool {
    let accepts_html = req
        .headers()
        .get_all(header::ACCEPT)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .any(|v| v.contains("text/html"));
    matches!(*req.method(), http::Method::GET | http::Method::HEAD) && accepts_html
}

/// The overlay: a document for a navigation, plain text for anything else.
/// 500, as Next's dev server answers a page that fails to compile. The
/// document loads the dev script from under `base_path`.
fn overlay_response(overlay: &Overlay, document: bool, base_path: &str) -> Response<ProxyBody> {
    let (body, content_type) = if document {
        (overlay.html(base_path), "text/html; charset=utf-8")
    } else {
        (overlay.text(), "text/plain; charset=utf-8")
    };
    uncached_response(StatusCode::INTERNAL_SERVER_ERROR, body, content_type)
}

/// A response the browser mustn't cache, since what `dev` serves changes
/// with every build.
fn uncached_response(
    status: StatusCode,
    body: impl Into<Bytes>,
    content_type: &'static str,
) -> Response<ProxyBody> {
    let mut res = full_response(status, body);
    let headers = res.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_static(content_type),
    );
    headers.insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    res
}

fn error_response(status: StatusCode, message: &str) -> Response<ProxyBody> {
    full_response(status, format!("cargo next dev: {message}\n"))
}
