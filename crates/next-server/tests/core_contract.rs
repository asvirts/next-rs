//! The server core's contract with the Adapters (ADR-0003): the Service is
//! `Clone + Send + 'static`, its futures are `Send`, and the core crates
//! depend on no async runtime, so they can't spawn.

use std::process::Command;

use http::Request;
use next_server::AppService;
use tower_service::Service;

fn assert_clone_send_static<T: Clone + Send + 'static>() {}
fn assert_send_static<T: Send + 'static>() {}

#[test]
fn the_service_is_clone_send_static_and_its_future_is_send() {
    assert_clone_send_static::<AppService>();
    assert_send_static::<<AppService as Service<Request<()>>>::Future>();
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
