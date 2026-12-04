//! Where `cargo next dev` and `cargo next start` listen: `-H` and
//! `[dev] host`, and the banner's `- Network:` line, which appears when the
//! server listens beyond loopback.

mod common;

use std::net::{SocketAddr, TcpStream};
use std::path::Path;

use common::{Dev, Start, free_port, get, new_app};

/// The address a `- Network:` banner line points at, which must be a
/// non-loopback address of this machine that the server answers on.
fn network_address(line: &str, port: u16) -> SocketAddr {
    let url = line
        .trim()
        .strip_prefix("- Network: http://")
        .unwrap_or_else(|| panic!("not a Network line: {line:?}"));
    let addr: SocketAddr = url
        .parse()
        .unwrap_or_else(|_| panic!("not an address: {line:?}"));
    assert_eq!(addr.port(), port, "{line}");
    assert!(!addr.ip().is_loopback(), "{line}");
    assert!(!addr.ip().is_unspecified(), "{line}");
    TcpStream::connect(addr).unwrap_or_else(|e| panic!("nothing answers on {line:?}: {e}"));
    addr
}

/// The line `dev`'s banner prints after `- Local:`.
fn line_after_local(dev: &Dev) -> String {
    dev.next_line()
}

fn write_dev_host(app: &Path, host: &str) {
    std::fs::write(app.join("next.toml"), format!("[dev]\nhost = \"{host}\"\n")).unwrap();
}

#[test]
fn dev_listens_on_localhost_by_default_with_no_network_line() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "dev_local");
    let dev = Dev::launch(&app);
    assert!(
        dev.local
            .ends_with(&format!("- Local: http://localhost:{}", dev.port)),
        "{}",
        dev.local
    );
    let next = line_after_local(&dev);
    assert!(!next.contains("Network"), "{next}");
}

#[test]
fn dev_h_listens_on_every_interface_and_prints_a_network_line() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "dev_network");
    for flag in ["-H", "--hostname", "--host"] {
        let port = free_port();
        let dev =
            Dev::launch_with_args(&app, &[flag, "0.0.0.0", "--port", &port.to_string()], port);
        assert!(
            dev.local
                .ends_with(&format!("- Local: http://localhost:{port}")),
            "{flag}: {}",
            dev.local
        );
        network_address(&line_after_local(&dev), port);
    }
}

#[test]
fn dev_host_in_next_toml_listens_there_and_h_overrides_it() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "dev_host");
    write_dev_host(&app, "0.0.0.0");

    let port = free_port();
    let dev = Dev::launch_with_args(&app, &["--port", &port.to_string()], port);
    let addr = network_address(&line_after_local(&dev), port);
    dev.wait_for_line(|l| l.contains("Ready in"));
    // The proxy answers on the machine's LAN address too.
    let (head, _) = get(port, "/");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    TcpStream::connect(addr).expect("dev answers on its Network address");
    drop(dev);

    // `-H` wins over next.toml.
    let port = free_port();
    let dev = Dev::launch_with_args(
        &app,
        &["-H", "localhost", "--port", &port.to_string()],
        port,
    );
    let next = line_after_local(&dev);
    assert!(!next.contains("Network"), "{next}");
}

#[test]
fn start_prints_a_network_line_for_its_default_host_but_not_for_loopback() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "start_network");

    let server = Start::run(&app);
    network_address(&server.next_line(), server.port);
    drop(server);

    let server = Start::run_with_args(&app, &["-H", "127.0.0.1"]);
    let next = server.next_line();
    assert!(!next.contains("Network"), "{next}");
}
