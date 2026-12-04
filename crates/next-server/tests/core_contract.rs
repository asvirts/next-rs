//! The server core's contract with the Adapters (ADR-0003): the Service is
//! `Clone + Send + 'static` for any request body, its futures are `Send`,
//! and the core crates depend on no async runtime, so they can't spawn.

use std::process::Command;

use http::Request;
use next_server::{AppService, Body};
use tower_service::Service;

/// Holds when `S` serves requests with a `B` body as every Adapter needs.
fn assert_service<S, B>()
where
    S: Service<Request<B>> + Clone + Send + 'static,
    S::Future: Send + 'static,
{
}

#[test]
fn the_service_is_clone_send_static_and_its_future_is_send() {
    // The body of a test's request, and a body that, like hyper's, isn't
    // `Sync` or `Unpin`.
    assert_service::<AppService, Body>();
    assert_service::<AppService, NotSyncBody>();
}

/// A request body that is `Send` and nothing more.
struct NotSyncBody(std::cell::Cell<()>, std::marker::PhantomPinned);

impl http_body::Body for NotSyncBody {
    type Data = bytes::Bytes;
    type Error = std::io::Error;

    fn poll_frame(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Result<http_body::Frame<bytes::Bytes>, std::io::Error>>> {
        std::task::Poll::Ready(None)
    }
}

#[test]
fn the_core_crates_depend_on_no_async_runtime() {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    for krate in ["next", "next-server", "next-view", "next-macros"] {
        let out = Command::new(&cargo)
            .args([
                "tree", "--quiet", "-p", krate, "--edges", "normal", "--prefix", "none",
                "--format", "{p}",
            ])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "cargo tree failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let tree = String::from_utf8(out.stdout).unwrap();
        for runtime in ["tokio ", "async-std ", "smol ", "async-executor "] {
            assert!(
                !tree.lines().any(|l| l.starts_with(runtime)),
                "`{krate}` depends on {runtime}:\n{tree}"
            );
        }
    }
}
