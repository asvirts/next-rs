//! The self-host Adapter: serves a next.rs app with hyper on tokio.
//!
//! `cargo next` generates an entry crate whose `main` calls [`run`]. App code
//! never names this crate.

#![warn(missing_docs)]

use std::io::Read as _;
use std::net::SocketAddr;
use std::time::{Duration, SystemTime};

use hyper::server::conn::http1;
use hyper_util::rt::TokioIo;
use hyper_util::server::graceful::GracefulShutdown;
use hyper_util::service::TowerToHyperService;
use next_server::{App, AppService, BoxFuture, Clock, Env, Platform};
use tokio::net::TcpListener;

pub use next_server::Mode;

/// How long open connections get to finish after a shutdown signal.
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(10);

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

/// The Platform this Adapter gives the app.
pub fn platform() -> Platform {
    Platform::builder(SystemClock, ProcessEnv).build()
}

/// Options read from the command line of the generated server binary.
#[derive(Debug)]
struct Options {
    addr: SocketAddr,
    /// Exit when stdin closes, so a dev child never outlives `cargo next dev`,
    /// even when that process is killed.
    watch_stdin: bool,
}

fn parse_args() -> Result<Options, String> {
    let mut host = String::from("127.0.0.1");
    let mut port: u16 = 3000;
    let mut watch_stdin = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--port" | "-p" => {
                let v = args.next().ok_or("--port needs a value")?;
                port = v.parse().map_err(|_| format!("invalid port `{v}`"))?;
            }
            "--host" | "-H" => host = args.next().ok_or("--host needs a value")?,
            "--watch-stdin" => watch_stdin = true,
            other => {
                return Err(format!(
                    "unknown argument `{other}`; expected --port, --host"
                ));
            }
        }
    }
    let addr = format!("{host}:{port}")
        .parse()
        .map_err(|_| format!("invalid address `{host}:{port}`"))?;
    Ok(Options { addr, watch_stdin })
}

/// Serves `app` in `mode` on the address given on the command line
/// (`--host`, default 127.0.0.1, and `--port`, default 3000), until SIGTERM
/// or Ctrl-C. Never returns: it exits the process.
pub fn run(app: App, mode: Mode) -> ! {
    let opts = parse_args().unwrap_or_else(|e| {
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
        let listener = TcpListener::bind(opts.addr)
            .await
            .map_err(|e| format!("couldn't listen on {}: {e}", opts.addr))?;
        serve(listener, app.service(platform(), mode)).await;
        Ok::<_, String>(())
    });
    if let Err(e) = result {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
    std::process::exit(0)
}

/// Serves `service` on `listener` until SIGTERM or Ctrl-C, then stops
/// accepting connections and lets open requests finish.
pub async fn serve(listener: TcpListener, service: AppService) {
    let graceful = GracefulShutdown::new();
    let shutdown = shutdown_signal();
    tokio::pin!(shutdown);
    loop {
        let (stream, _) = tokio::select! {
            conn = listener.accept() => match conn {
                Ok(conn) => conn,
                Err(e) => {
                    eprintln!("warning: accept failed: {e}");
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    continue;
                }
            },
            () = &mut shutdown => break,
        };
        let service = TowerToHyperService::new(service.clone());
        let conn = http1::Builder::new().serve_connection(TokioIo::new(stream), service);
        let conn = graceful.watch(conn);
        tokio::spawn(async move {
            // A client hanging up mid-response isn't the server's error.
            let _ = conn.await;
        });
    }
    drop(listener);
    // Idle keep-alive connections close at once; busy ones after their
    // response. A request that never finishes doesn't hold the exit forever.
    let _ = tokio::time::timeout(SHUTDOWN_TIMEOUT, graceful.shutdown()).await;
}

/// Resolves on Ctrl-C or, on Unix, SIGTERM (what process managers and
/// `cargo next dev` send to stop a server).
async fn shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut term) = signal(SignalKind::terminate()) {
            tokio::select! {
                () = ctrl_c() => {}
                _ = term.recv() => {}
            }
            return;
        }
    }
    ctrl_c().await;
}

/// Resolves on Ctrl-C; never, if the handler can't be installed.
async fn ctrl_c() {
    if tokio::signal::ctrl_c().await.is_err() {
        std::future::pending::<()>().await;
    }
}
