//! `cargo next dev`: build the dev server, run it as a child process, and
//! proxy the app's port to it.
//!
//! The proxy owns the port the browser talks to, so later the child can be
//! rebuilt and restarted behind it while requests wait.

use std::convert::Infallible;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, anyhow, bail};
use bytes::Bytes;
use http::{Request, Response, StatusCode};
use http_body_util::combinators::BoxBody;
use http_body_util::{BodyExt as _, Full};
use hyper::body::Incoming;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::{TokioExecutor, TokioIo};
use tokio::net::TcpListener;
use tokio::process::{Child, Command};

use crate::project::{Entry, Project};

type ProxyBody = BoxBody<Bytes, Box<dyn std::error::Error + Send + Sync>>;
type HttpClient = Client<HttpConnector, Incoming>;

/// How long a freshly started child server has to start accepting
/// connections.
const STARTUP_TIMEOUT: Duration = Duration::from_secs(30);

pub fn run(port: u16) -> Result<()> {
    let project = Project::discover()?;
    let entry = project.write_entry(Entry::HyperDev)?;
    let exe = project.build(Entry::HyperDev, &entry)?;

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(serve(&project, &exe, port))
}

async fn serve(project: &Project, exe: &Path, port: u16) -> Result<()> {
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let listener = TcpListener::bind(addr).await.map_err(|e| match e.kind() {
        std::io::ErrorKind::AddrInUse => {
            anyhow!("port {port} is already in use; pass another with --port")
        }
        _ => anyhow!("couldn't listen on {addr}: {e}"),
    })?;

    let child_port = free_port()?;
    let mut child = spawn_child(project, exe, child_port)?;
    // Hold the child's stdin for as long as we run: the child exits when it
    // closes. `Child::wait` would otherwise close it before waiting.
    let _stdin = child.stdin.take();
    wait_until_ready(&mut child, child_port).await?;

    println!(
        "  ▲ next.rs {} (dev)\n  - Local: http://localhost:{port}\n",
        env!("CARGO_PKG_VERSION")
    );

    let client: HttpClient = Client::builder(TokioExecutor::new()).build_http();
    tokio::select! {
        () = proxy(listener, client, child_port) => Ok(()),
        _ = tokio::signal::ctrl_c() => Ok(()),
        status = child.wait() => {
            let status = status?;
            bail!("the dev server exited unexpectedly ({status})")
        }
    }
}

fn free_port() -> Result<u16> {
    let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .context("couldn't find a free port")?;
    Ok(listener.local_addr()?.port())
}

fn spawn_child(project: &Project, exe: &Path, port: u16) -> Result<Child> {
    Command::new(exe)
        .args([
            "--host",
            "127.0.0.1",
            "--port",
            &port.to_string(),
            "--watch-stdin",
        ])
        .current_dir(&project.dir)
        // The child exits when this pipe closes, so it never outlives us.
        .stdin(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .with_context(|| format!("couldn't start {}", exe.display()))
}

async fn wait_until_ready(child: &mut Child, port: u16) -> Result<()> {
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            bail!("the dev server exited during startup ({status})");
        }
        if tokio::net::TcpStream::connect((Ipv4Addr::LOCALHOST, port))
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

async fn proxy(listener: TcpListener, client: HttpClient, child_port: u16) {
    loop {
        let Ok((stream, _)) = listener.accept().await else {
            continue;
        };
        let client = client.clone();
        tokio::spawn(async move {
            let service = service_fn(move |req| forward(client.clone(), child_port, req));
            let _ = http1::Builder::new()
                .serve_connection(TokioIo::new(stream), service)
                .await;
        });
    }
}

async fn forward(
    client: HttpClient,
    child_port: u16,
    mut req: Request<Incoming>,
) -> Result<Response<ProxyBody>, Infallible> {
    let path = req.uri().path_and_query().map_or("/", |p| p.as_str());
    let uri = format!("http://127.0.0.1:{child_port}{path}");
    *req.uri_mut() = match uri.parse() {
        Ok(uri) => uri,
        Err(_) => {
            return Ok(error_response(
                StatusCode::BAD_REQUEST,
                "invalid request path",
            ));
        }
    };
    Ok(match client.request(req).await {
        Ok(res) => res.map(|body| body.map_err(Into::into).boxed()),
        Err(e) => error_response(
            StatusCode::BAD_GATEWAY,
            &format!("the dev server didn't answer: {e}"),
        ),
    })
}

fn error_response(status: StatusCode, message: &str) -> Response<ProxyBody> {
    let body = Full::new(Bytes::from(format!("cargo next dev: {message}\n")))
        .map_err(|never| match never {})
        .boxed();
    let mut res = Response::new(body);
    *res.status_mut() = status;
    res
}
