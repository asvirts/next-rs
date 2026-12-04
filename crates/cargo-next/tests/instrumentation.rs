//! An app's `instrumentation.rs` through the real `cargo next start`: `init`
//! runs once before the server serves, and the server exits with its error
//! if it fails; `on_request_error` is given each failure, with the digest
//! the 500 shows, while the default subscriber still logs it.

mod common;

use std::path::Path;

use common::{HyperOutputLock, Start, cargo_next, free_port, get, new_app};

/// An `init` that writes `init ran` to the file `NEXT_RS_INIT_OUT` names,
/// or fails with `NEXT_RS_INIT_FAIL`'s message, and an `on_request_error`
/// that prints what it's given to stderr.
const INSTRUMENTATION: &str = r#"pub fn init() -> next::Result<()> {
    if let Ok(reason) = std::env::var("NEXT_RS_INIT_FAIL") {
        return Err(next::Error::msg(reason));
    }
    std::fs::write(std::env::var("NEXT_RS_INIT_OUT")?, "init ran")?;
    Ok(())
}

pub fn on_request_error(_error: &next::Error, req: &next::RequestHead, ctx: &next::ErrorContext) {
    eprintln!(
        "on_request_error: {} {} {:?} {}",
        req.path(),
        ctx.route_path,
        ctx.route_type,
        ctx.digest
    );
}
"#;

/// A page that fails.
const BROKEN: &str = "use next::View;\n\n\
    pub fn page() -> next::Result<impl View> {\n    \
    Err::<(), _>(next::Error::msg(\"the dashboard failed\"))\n}\n";

fn write(app: &Path, file: &str, contents: &str) {
    let path = app.join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, contents).unwrap();
}

/// The digest a production 500 shows, from its `Digest: ` line.
fn digest(body: &str) -> String {
    let (_, rest) = body
        .split_once("Digest: ")
        .unwrap_or_else(|| panic!("no digest in:\n{body}"));
    let digest: String = rest
        .chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect();
    assert!(!digest.is_empty(), "an empty digest in:\n{body}");
    digest
}

#[test]
fn start_runs_init_before_serving_and_exits_with_its_error_when_it_fails() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "instrumented");
    write(&app, "instrumentation.rs", INSTRUMENTATION);
    write(&app, "app/broken/page.rs", BROKEN);
    let marker = tmp.path().join("init.txt");
    let _hyper_output = HyperOutputLock::acquire();

    // `init` has run by the time the server says where it listens.
    let mut server = Start::run_with_env(&app, &[("NEXT_RS_INIT_OUT", marker.to_str().unwrap())]);
    assert_eq!(std::fs::read_to_string(&marker).unwrap(), "init ran");

    // A failure goes to `on_request_error` with the digest the 500 shows,
    // and the default subscriber logs it too, as `init` installed none.
    let (head, body) = get(server.port, "/broken");
    assert!(head.starts_with("HTTP/1.1 500"), "{head}");
    let digest = digest(&body);
    let (status, stderr) = server.stop();
    assert!(status.success(), "start exited with {status}:\n{stderr}");
    let reported: Vec<&str> = stderr
        .lines()
        .filter(|line| line.starts_with("on_request_error:"))
        .collect();
    assert_eq!(
        reported,
        [format!("on_request_error: /broken /broken Render {digest}")],
        "{stderr}"
    );
    let logged = stderr
        .lines()
        .find(|line| !line.starts_with("on_request_error:") && line.contains(&digest))
        .unwrap_or_else(|| panic!("the log doesn't mention digest {digest}:\n{stderr}"));
    assert!(logged.contains("the dashboard failed"), "{logged}");

    // An `init` that fails stops the server before it listens.
    let out = cargo_next(&app, &["start", "--port", &free_port().to_string()])
        .env("NEXT_RS_INIT_FAIL", "the database is down")
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert!(
        stderr.contains("error: instrumentation.rs's `init` failed: the database is down"),
        "{stderr}"
    );
    assert!(
        !String::from_utf8_lossy(&out.stdout).contains("Local:"),
        "it listened"
    );
}
