//! The self-host Adapter: serves a next.rs app with hyper on tokio.
//!
//! `cargo next` generates an entry crate whose `main` calls [`run`]. App code
//! never names this crate.

#![warn(missing_docs)]

use std::io::Read as _;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use bytes::Bytes;
use hyper::server::conn::http1;
use hyper_util::rt::TokioIo;
use hyper_util::server::graceful::GracefulShutdown;
use hyper_util::service::TowerToHyperService;
use next_server::{App, AppService, BoxFuture, Clock, Env, Files, Platform, file_in_folder};
use tokio::net::TcpListener;

pub use next_server::{Manifest, Mode};

/// The system clock, with tokio timers.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> SystemTime {
        SystemTime::now()
    }

    fn sleep(&self, duration: Duration) -> BoxFuture<'static, ()> {
        Box::pin(tokio::time::sleep(duration))
    }
}

/// The process's environment variables. `cargo next` loads `.env` files into
/// the process before it starts.
#[derive(Debug, Default, Clone, Copy)]
pub struct ProcessEnv;

impl Env for ProcessEnv {
    fn var(&self, name: &str) -> Option<String> {
        std::env::var(name).ok()
    }
}

/// Files read from a folder on disk on every request, with tokio's async
/// file reads, so an edit shows up without a restart.
#[derive(Debug, Clone)]
pub struct FolderFiles {
    dir: PathBuf,
}

impl FolderFiles {
    /// The files in `dir`, served at the site root.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// The folder this Adapter serves files from in `mode`: the `static/`
    /// folder beside the server binary in production (`cargo next build`
    /// copies `public/` there), and otherwise the app's `public/` folder,
    /// which `cargo next dev` runs the server in.
    pub fn for_mode(mode: Mode) -> Self {
        let dir = match mode {
            Mode::Production => std::env::current_exe()
                .ok()
                .and_then(|exe| Some(exe.parent()?.join("static")))
                .unwrap_or_else(|| PathBuf::from("static")),
            Mode::Development | Mode::Test => PathBuf::from("public"),
        };
        Self::new(dir)
    }
}

impl Files for FolderFiles {
    fn get(&self, path: &str) -> BoxFuture<'_, Option<Bytes>> {
        let file = file_in_folder(&self.dir, path);
        Box::pin(async move { tokio::fs::read(file?).await.ok().map(Bytes::from) })
    }
}

/// The Platform this Adapter gives the app in `mode`.
pub fn platform(mode: Mode) -> Platform {
    Platform::builder(SystemClock, ProcessEnv)
        .files(FolderFiles::for_mode(mode))
        .build()
}

/// Options read from the command line of the generated server binary.
#[derive(Debug)]
struct Options {
    addr: SocketAddr,
    /// Exit when stdin closes, so a dev child never outlives `cargo next dev`,
    /// even when that process is killed.
    watch_stdin: bool,
    /// The `.env` files `cargo next start` loaded into the environment, for
    /// the banner to list.
    env_files: Vec<String>,
}

/// Reads the server's options from its arguments (without the program
/// name).
fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Options, String> {
    // Every interface, as `next start` listens: a server in a container or
    // behind a proxy is reached from outside the machine.
    let mut host = String::from("0.0.0.0");
    let mut port: u16 = 3000;
    let mut watch_stdin = false;
    let mut env_files = Vec::new();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--port" | "-p" => {
                let v = args.next().ok_or("--port needs a value")?;
                port = v.parse().map_err(|_| format!("invalid port `{v}`"))?;
            }
            "--host" | "-H" => host = args.next().ok_or("--host needs a value")?,
            "--watch-stdin" => watch_stdin = true,
            "--env-files" => {
                let v = args.next().ok_or("--env-files needs a value")?;
                env_files = v
                    .split(',')
                    .filter(|f| !f.is_empty())
                    .map(String::from)
                    .collect();
            }
            other => {
                return Err(format!(
                    "unknown argument `{other}`; expected --port, --host"
                ));
            }
        }
    }
    // An IP address, or a name such as `localhost` to look up.
    let addr = std::net::ToSocketAddrs::to_socket_addrs(&(host.as_str(), port))
        .ok()
        .and_then(|mut addrs| addrs.next())
        .ok_or_else(|| format!("invalid host `{host}`"))?;
    Ok(Options {
        addr,
        watch_stdin,
        env_files,
    })
}

/// The banner's lines that say where a server listening on `addr` is, as
/// `next dev` and `next start` print them: `  - Local: http://localhost:3000`
/// and, when it listens beyond loopback, `  - Network:` with an address of
/// this machine that other devices on its network can open.
pub fn address_lines(addr: SocketAddr) -> String {
    let ip = addr.ip();
    let local = if ip.is_loopback() || ip.is_unspecified() {
        format!("http://localhost:{}", addr.port())
    } else {
        format!("http://{addr}")
    };
    let mut lines = format!("  - Local: {local}");
    if let Some(network) = network_ip(ip) {
        lines.push_str(&format!(
            "\n  - Network: http://{}",
            SocketAddr::new(network, addr.port())
        ));
    }
    lines
}

/// The address other devices reach a server listening on `ip` at: `ip`
/// itself when it's one interface's, and the machine's LAN address when it's
/// every interface's. `None` on loopback, or when the machine has no route
/// off it.
fn network_ip(ip: IpAddr) -> Option<IpAddr> {
    if ip.is_loopback() {
        return None;
    }
    if !ip.is_unspecified() {
        return Some(ip);
    }
    // The address the machine would send from to reach another network:
    // connecting a UDP socket only picks the route, and sends nothing.
    // TEST-NET-1 is reserved, so no host ever has that address.
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    let lan = socket.local_addr().ok()?.ip();
    (!lan.is_loopback() && !lan.is_unspecified()).then_some(lan)
}

/// How long a stopping server waits for the requests it's answering to
/// finish before it exits anyway.
pub const DRAIN_TIMEOUT: Duration = Duration::from_secs(10);

/// Serves `app` in `mode` on the address given on the command line
/// (`--host`, default 0.0.0.0, and `--port`, default 3000), until SIGTERM
/// or Ctrl-C, then finishes the requests in flight (for up to
/// [`DRAIN_TIMEOUT`]) and exits 0. Never returns.
///
/// Before it listens, it runs the `init` of the app's `instrumentation.rs`,
/// and exits 1 with its error if it fails. Then, unless `init` installed a
/// global `tracing` subscriber, it installs one that logs to stderr.
pub fn run(app: App, mode: Mode) -> ! {
    run_with_manifest(app, mode, Manifest::new())
}

/// [`run`] with the build manifest that `cargo next build` compiled into the
/// production entry crate.
pub fn run_with_manifest(app: App, mode: Mode, _manifest: Manifest) -> ! {
    // Reserved: the manifest is compiled in now so the entry crate's shape is
    // final (ADR-0010), but nothing reads it until it carries the islands
    // bundle's URL and the build ID (ADR-0010) and the app stylesheet
    // (ADR-0018).
    let opts = parse_args(std::env::args().skip(1)).unwrap_or_else(|e| {
        eprintln!("error: {e}");
        std::process::exit(2)
    });
    if opts.watch_stdin {
        std::thread::spawn(|| {
            let mut sink = [0u8; 64];
            while matches!(std::io::stdin().read(&mut sink), Ok(n) if n > 0) {}
            std::process::exit(0);
        });
    }
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap_or_else(|e| {
            eprintln!("error: couldn't start the tokio runtime: {e}");
            std::process::exit(1)
        });
    let result = runtime.block_on(async {
        let platform = platform(mode);
        // The app's `instrumentation.rs` `init` runs first, once, and may
        // install the app's own subscriber; the server stops if it fails.
        app.init(platform.clone(), mode)
            .await
            .map_err(|e| format!("instrumentation.rs's `init` failed: {e:#}"))?;
        // The framework logs through `tracing`: a failed page's full error
        // goes to stderr next to the digest its 500 shows, unless `init`
        // installed a subscriber of its own.
        let _ = tracing_subscriber::fmt()
            .with_writer(std::io::stderr)
            .try_init();
        let listener = TcpListener::bind(opts.addr)
            .await
            .map_err(|e| format!("couldn't listen on {}: {e}", opts.addr))?;
        let shutdown = shutdown_signal();
        if mode == Mode::Production {
            println!(
                "  ▲ next.rs {}\n{}",
                env!("CARGO_PKG_VERSION"),
                address_lines(opts.addr)
            );
            if let Some(line) = next_server::env_files::banner_line(&opts.env_files) {
                println!("{line}");
            }
            println!();
        }
        serve(listener, app.service(platform, mode), shutdown).await;
        Ok::<_, String>(())
    });
    if let Err(e) = result {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
    std::process::exit(0)
}

/// Serves `service` on `listener` until `shutdown` resolves. Then it stops
/// accepting connections, lets the requests in flight finish, closing each
/// connection after its response, and returns once they have, or after
/// [`DRAIN_TIMEOUT`].
pub async fn serve(listener: TcpListener, service: AppService, shutdown: impl Future<Output = ()>) {
    let connections = GracefulShutdown::new();
    let mut shutdown = std::pin::pin!(shutdown);
    loop {
        let accepted = tokio::select! {
            accepted = listener.accept() => accepted,
            () = &mut shutdown => break,
        };
        let stream = match accepted {
            Ok((stream, _)) => stream,
            Err(e) => {
                eprintln!("warning: accept failed: {e}");
                tokio::time::sleep(Duration::from_millis(50)).await;
                continue;
            }
        };
        let connection = http1::Builder::new().serve_connection(
            TokioIo::new(stream),
            TowerToHyperService::new(service.clone()),
        );
        let connection = connections.watch(connection);
        tokio::spawn(async move {
            // A client hanging up mid-response isn't the server's error.
            let _ = connection.await;
        });
    }
    drop(listener);
    if tokio::time::timeout(DRAIN_TIMEOUT, connections.shutdown())
        .await
        .is_err()
    {
        eprintln!(
            "warning: requests were still open {}s after the server was asked to stop",
            DRAIN_TIMEOUT.as_secs()
        );
    }
}

/// Listens for SIGTERM and Ctrl-C (SIGINT) and resolves on the first, so the
/// server exits cleanly under process managers. The handlers are installed
/// when this is called, not when the future is first polled, so a signal that
/// arrives as soon as the server says it's ready still shuts it down cleanly.
/// Call it inside the runtime.
fn shutdown_signal() -> impl Future<Output = ()> {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut sigterm = signal(SignalKind::terminate()).ok();
        let mut sigint = signal(SignalKind::interrupt()).ok();
        async move {
            let term = async {
                match &mut sigterm {
                    Some(s) => drop(s.recv().await),
                    None => std::future::pending().await,
                }
            };
            let int = async {
                match &mut sigint {
                    Some(s) => drop(s.recv().await),
                    None => std::future::pending().await,
                }
            };
            tokio::select! {
                () = term => {}
                () = int => {}
            }
        }
    }
    #[cfg(not(unix))]
    async {
        if tokio::signal::ctrl_c().await.is_err() {
            std::future::pending::<()>().await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(args: &[&str]) -> Result<Options, String> {
        parse_args(args.iter().map(|a| (*a).to_owned()))
    }

    #[test]
    fn the_server_listens_on_every_interface_on_port_3000_by_default() {
        assert_eq!(args(&[]).unwrap().addr, "0.0.0.0:3000".parse().unwrap());
    }

    #[test]
    fn host_and_port_can_be_given() {
        let opts = args(&["-H", "127.0.0.1", "--port", "8080"]).unwrap();
        assert_eq!(opts.addr, "127.0.0.1:8080".parse().unwrap());
        let opts = args(&["--host", "::1", "-p", "1"]).unwrap();
        assert_eq!(opts.addr, "[::1]:1".parse().unwrap());
        let opts = args(&["--host", "localhost"]).unwrap();
        assert!(opts.addr.ip().is_loopback(), "{:?}", opts.addr);
    }

    #[test]
    fn the_banner_has_a_network_line_only_beyond_loopback() {
        assert_eq!(
            address_lines("127.0.0.1:3000".parse().unwrap()),
            "  - Local: http://localhost:3000"
        );
        assert_eq!(
            address_lines("[::1]:3000".parse().unwrap()),
            "  - Local: http://localhost:3000"
        );
        assert_eq!(
            address_lines("192.168.1.20:4000".parse().unwrap()),
            "  - Local: http://192.168.1.20:4000\n  - Network: http://192.168.1.20:4000"
        );
    }
}
