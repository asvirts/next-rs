//! `next.toml` through the real binary: `cargo next` reads it before
//! compiling anything, build.rs compiles its values into the app, and
//! `cargo next dev` rebuilds when it changes.

mod common;

use std::net::{Ipv4Addr, TcpStream};
use std::path::Path;

use common::{
    BUILDING, Dev, HyperOutputLock, Start, cargo, cargo_next, free_port, get, header, new_app,
};

/// The diagnostic for [`TYPO`], as every command prints it.
const DIAGNOSTIC: &str = "next.toml:1:1: unknown key `trailing_slashes`; did you mean \
                          `trailing_slash`?";
const TYPO: &str = "trailing_slashes = true\n";

fn write_config(app: &Path, contents: &str) {
    std::fs::write(app.join("next.toml"), contents).unwrap();
}

fn write_page(app: &Path, file: &str, contents: &str) {
    let path = app.join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, contents).unwrap();
}

/// A page at `/about` with "About" in its heading.
fn add_about_page(app: &Path) {
    write_page(
        app,
        "app/about/page.rs",
        "use next::{View, rsx};\n\npub fn page() -> impl View {\n    \
         rsx! { h1 { \"About\" } }\n}\n",
    );
}

/// Runs `cargo next <args>` in `app`, checks that it fails, and returns
/// what it printed, stdout then stderr.
fn fails(app: &Path, args: &[&str]) -> String {
    let out = cargo_next(app, args).output().unwrap();
    let printed = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        !out.status.success(),
        "`cargo next {args:?}` succeeded:\n{printed}"
    );
    printed
}

#[test]
fn a_typo_fails_dev_build_and_start_before_anything_compiles() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "typo");
    write_config(&app, TYPO);

    let port = free_port().to_string();
    for args in [
        &["build"][..],
        &["dev", "--port", &port],
        &["start", "--port", &port],
    ] {
        let printed = fails(&app, args);
        assert!(
            printed.contains(&format!("error: {DIAGNOSTIC}")),
            "{args:?}: {printed}"
        );
        for compiling in ["Compiling", BUILDING, "Local:"] {
            assert!(!printed.contains(compiling), "{args:?}: {printed}");
        }
    }
}

#[test]
fn plain_cargo_build_fails_with_the_same_diagnostic() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "typo_cargo");
    write_config(&app, TYPO);

    let out = cargo(&app, &["build"]).output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "the build succeeded:\n{stderr}");
    assert!(stderr.contains(DIAGNOSTIC), "{stderr}");
}

#[test]
fn dev_listens_on_the_dev_port_from_next_toml_and_port_overrides_it() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "dev_port");
    let port = free_port();
    write_config(&app, &format!("[dev]\nport = {port}\n"));

    let dev = Dev::launch_with_args(&app, &[], port);
    assert!(
        dev.local.ends_with(&format!("http://localhost:{port}")),
        "{}",
        dev.local
    );
    TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("dev listens on [dev] port");
    drop(dev);

    let other = free_port();
    let dev = Dev::launch_with_args(&app, &["--port", &other.to_string()], other);
    assert!(
        dev.local.ends_with(&format!("http://localhost:{other}")),
        "{}",
        dev.local
    );
    TcpStream::connect((Ipv4Addr::LOCALHOST, other)).expect("dev listens on --port");
}

#[test]
fn editing_next_toml_rebuilds_and_a_dev_change_asks_for_a_restart() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "edit_config");
    add_about_page(&app);
    write_config(&app, "trailing_slash = false\n");
    let dev = Dev::start(&app);

    let (head, _) = get(dev.port, "/about");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");

    write_config(&app, "trailing_slash = true\n");
    dev.wait_for_line(|l| l.contains("Compiled in"));
    let (head, _) = get(dev.port, "/about");
    assert!(head.starts_with("HTTP/1.1 308"), "{head}");
    assert_eq!(header(&head, "location"), Some("/about/"));
    let (head, body) = get(dev.port, "/about/");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(body.contains("<h1>About</h1>"), "{body}");

    write_config(&app, "trailing_slash = true\n\n[dev]\nport = 4123\n");
    let line = dev.wait_for_line(|l| l.contains("[dev]") || l.contains("Compiled in"));
    assert!(line.contains("restart `cargo next dev`"), "{line}");
    // dev stays on its port until it's restarted.
    dev.wait_for_line(|l| l.contains("Compiled in"));
    let (head, _) = get(dev.port, "/about/");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
}

#[test]
fn start_serves_with_trailing_slash_and_search_params() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "start_config");
    write_config(&app, "trailing_slash = true\n");
    write_page(
        &app,
        "app/search/page.rs",
        "use next::{View, rsx};\n\n\
         pub async fn page() -> next::Result<impl View> {\n    \
         let query = next::search_params().await?;\n    \
         let q = query.get(\"q\").unwrap_or_default().to_owned();\n    \
         Ok(rsx! { p { id: \"q\", {q} } })\n}\n",
    );
    let server = Start::run(&app);

    let (head, _) = get(server.port, "/search?q=a+b%21");
    assert!(head.starts_with("HTTP/1.1 308"), "{head}");
    assert_eq!(header(&head, "location"), Some("/search/?q=a+b%21"));

    let (head, body) = get(server.port, "/search/?q=a+b%21");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(body.contains(r#"<p id="q">a b!</p>"#), "{body}");
}

#[test]
fn an_adapter_that_arrives_later_fails_build_and_adapter_overrides_it() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "adapter");
    let _hyper_output = HyperOutputLock::acquire();

    for adapter in ["vercel", "cloudflare", "static"] {
        write_config(&app, &format!("adapter = \"{adapter}\"\n"));
        let printed = fails(&app, &["build"]);
        assert!(
            printed.contains(&format!(
                "error: the `{adapter}` Adapter arrives in a later version of next.rs"
            )),
            "{printed}"
        );
        assert!(!printed.contains(BUILDING), "{printed}");
    }

    // `--adapter` wins over next.toml, both ways.
    let out = cargo_next(&app, &["build", "--adapter", "hyper"])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "build failed:\n{stderr}");
    assert!(stderr.contains(BUILDING), "{stderr}");

    write_config(&app, "adapter = \"hyper\"\n");
    let printed = fails(&app, &["build", "--adapter", "vercel"]);
    assert!(
        printed.contains("the `vercel` Adapter arrives in a later version"),
        "{printed}"
    );

    // A name that is no Adapter's gets a did-you-mean.
    let printed = fails(&app, &["build", "--adapter", "vercell"]);
    assert!(
        printed.contains("unknown Adapter `vercell`; did you mean `vercel`?"),
        "{printed}"
    );
}

#[test]
fn a_next_toml_created_while_dev_runs_takes_effect() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "new_config");
    std::fs::remove_file(app.join("next.toml")).unwrap();
    add_about_page(&app);
    let dev = Dev::start(&app);
    let (head, _) = get(dev.port, "/about");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");

    write_config(&app, "trailing_slash = true\n");
    dev.wait_for_line(|l| l.contains("Compiled in"));
    let (head, _) = get(dev.port, "/about");
    assert!(head.starts_with("HTTP/1.1 308"), "{head}");
    assert_eq!(header(&head, "location"), Some("/about/"));

    // It's watched from now on.
    write_config(&app, "trailing_slash = false\n");
    dev.wait_for_line(|l| l.contains("Compiled in"));
    let (head, _) = get(dev.port, "/about");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
}

#[test]
fn dev_dating_app_for_build_rs_does_not_restart_the_build() {
    let tmp = tempfile::tempdir().unwrap();
    // `cargo next new` writes a next.toml, so the first build dates `app/`
    // for build.rs to see it. That's no edit, and nothing else changes.
    let app = new_app(tmp.path(), "dated");
    let dev = Dev::launch(&app);
    let line = dev.wait_for_line(|l| l.contains("restarting the build") || l.contains("Ready in"));
    assert!(
        line.contains("Ready in"),
        "dating app/ restarted the build: {line}"
    );
}

/// Runs plain `cargo build` in `app` and returns whether it ran the app's
/// build.rs.
fn cargo_build_reran_build_rs(app: &Path) -> bool {
    // Uncoloured whatever CARGO_TERM_COLOR says (CI sets `always`), or each
    // line starts with an escape code instead of "Running".
    let out = cargo(app, &["build", "--verbose", "--color", "never"])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "the build failed:\n{stderr}");
    // The line that runs the compiled script, whose name depends on cargo's
    // version; not the one that compiles it.
    stderr.lines().any(|l| {
        l.trim_start().starts_with("Running")
            && (l.ends_with("build-script-build`") || l.ends_with("build_script_build`"))
    })
}

#[test]
fn plain_cargo_build_reruns_build_rs_only_when_something_changed() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "rerun");
    let _hyper_output = HyperOutputLock::acquire();

    // With no `public/`, and with one.
    cargo_build_reran_build_rs(&app);
    assert!(!cargo_build_reran_build_rs(&app), "a second build reran it");
    std::fs::create_dir(app.join("public")).unwrap();
    std::fs::write(app.join("public/robots.txt"), "User-agent: *\n").unwrap();
    // Under plain cargo, a `public/` created later is picked up at the next
    // change to `app/`.
    write_page(
        &app,
        "app/page.rs",
        &std::fs::read_to_string(app.join("app/page.rs")).unwrap(),
    );
    assert!(cargo_build_reran_build_rs(&app));
    assert!(!cargo_build_reran_build_rs(&app), "a second build reran it");

    // `cargo next` noticing a new file makes the next plain build rerun it
    // once, and no more: they don't keep rerunning each other's.
    std::fs::remove_file(app.join("next.toml")).unwrap();
    assert!(cargo_build_reran_build_rs(&app));
    let out = cargo_next(&app, &["build"]).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    write_config(&app, "trailing_slash = true\n");
    let out = cargo_next(&app, &["build"]).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(cargo_build_reran_build_rs(&app));
    assert!(!cargo_build_reran_build_rs(&app), "a second build reran it");
    let out = cargo_next(&app, &["build"]).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        !cargo_build_reran_build_rs(&app),
        "cargo next build made it rerun"
    );
}
