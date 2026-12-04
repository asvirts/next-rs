//! The `cargo next dev` reload loop: saving a file rebuilds the Server build,
//! restarts the child server and reloads every open tab over SSE.
//!
//! These tests wait on events (a line on stdout, an SSE message), never on
//! fixed sleeps.

mod common;

use std::time::{Duration, Instant};

use common::{
    CLIENT_PATH, Dev, EVENTS_PATH, EventStream, add_public_files, assert_serves_public_files,
    dev_script, get, get_bytes, new_app, write_home_page,
};

/// The time between the saves of a burst: long enough for each to arrive as
/// its own file event, well inside the debounce window.
const SAVE_GAP: Duration = Duration::from_millis(20);

/// `cargo next dev`'s debounce window (`DEBOUNCE` in src/dev.rs): changes
/// that arrive closer together than this make one rebuild.
const DEBOUNCE: Duration = Duration::from_millis(100);

/// How many times to try saving a burst before giving up.
const BURST_TRIES: usize = 5;

#[test]
fn editing_the_home_page_reloads_open_tabs_with_the_new_html() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "reload");
    let dev = Dev::start(&app);

    // Documents from `dev` load the dev script at the end of `body`, and the
    // proxy serves it.
    let (_, body) = get(dev.port, "/");
    let script = format!("{}</body>", dev_script());
    assert!(body.contains(&script), "{body}");
    let (head, js) = get(dev.port, CLIENT_PATH);
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(
        head.to_ascii_lowercase()
            .contains("content-type: text/javascript"),
        "{head}"
    );
    assert!(js.contains(EVENTS_PATH), "{js}");

    let tab = EventStream::open(dev.port, EVENTS_PATH);
    write_home_page(&app, "Edited");
    assert!(tab.next().starts_with("event: reload\n"));

    let (head, body) = get(dev.port, "/");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(body.contains("<h1>Edited</h1>"), "{body}");
    assert!(body.contains(&script), "{body}");
}

#[test]
fn a_burst_of_saves_makes_one_rebuild() {
    let mut slowest = Vec::new();
    for _ in 0..BURST_TRIES {
        match try_a_burst_of_saves() {
            Ok(()) => return,
            Err(gap) => slowest.push(gap),
        }
    }
    panic!(
        "no burst of saves landed inside the debounce window in {BURST_TRIES} tries; the widest \
         gaps between saves were {slowest:?}"
    );
}

/// Saves a burst into a fresh app under `dev` and checks it made one build
/// and one reload. Returns the widest gap between two saves instead when
/// the saves themselves were too slow to make a burst.
fn try_a_burst_of_saves() -> Result<(), Duration> {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "burst");
    let dev = Dev::start(&app);
    let tab = EventStream::open(dev.port, EVENTS_PATH);

    // An editor's "save all": each of the app's files saved once, a few
    // milliseconds apart, the home page with new text. This spaces the
    // input; it waits on nothing. Each file once, since writing a file again
    // while the disk is busy can wait for its last write to reach the disk.
    let mut saves = Vec::new();
    for file in ["build.rs", "next.toml", "src/lib.rs", "app/layout.rs"] {
        let path = app.join(file);
        let contents = std::fs::read(&path).unwrap();
        let start = Instant::now();
        std::fs::write(&path, contents).unwrap();
        saves.push((start, Instant::now()));
        std::thread::sleep(SAVE_GAP);
    }
    let start = Instant::now();
    write_home_page(&app, "Saved");
    saves.push((start, Instant::now()));
    // A write can still block while the disk is busy, as it is while the
    // other tests build. Saves that end up as far apart as the debounce
    // window are rightly separate rebuilds, and say nothing about it. A
    // save's file event comes while it's written, so two saves' events are
    // at most this far apart; half the window is left for the watcher.
    let widest = saves
        .windows(2)
        .map(|pair| pair[1].1 - pair[0].0)
        .max()
        .unwrap();
    if widest >= DEBOUNCE / 2 {
        return Err(widest);
    }
    assert!(tab.next().starts_with("event: reload\n"));
    let (_, body) = get(dev.port, "/");
    assert!(body.contains("<h1>Saved</h1>"), "{body}");

    // A later save marks the end of the burst's output: everything printed
    // before its rebuild belongs to the burst.
    write_home_page(&app, "After the burst");
    assert!(tab.next().starts_with("event: reload\n"));
    let mut compiles = 0;
    let mut builds = 0;
    while builds < 2 {
        let line = dev.wait_for_line(|l| l.contains("Compiling") || l.contains("Compiled"));
        if line.contains("Compiling") {
            compiles += 1;
        } else {
            builds += 1;
        }
    }
    assert_eq!(compiles, 2, "the burst should start one build");
    assert!(
        tab.events.try_recv().is_err(),
        "the burst should send one reload"
    );
    Ok(())
}

#[test]
fn a_save_during_a_build_cancels_it_and_the_newest_content_wins() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "cancel");
    let dev = Dev::start(&app);
    let tab = EventStream::open(dev.port, EVENTS_PATH);

    write_home_page(&app, "Older");
    dev.wait_for_line(|l| l.contains("Compiling"));
    write_home_page(&app, "Newer");
    dev.wait_for_line(|l| l.contains("restarting the build"));

    // A request sent mid-rebuild waits for the new server instead of
    // failing.
    let (head, body) = get(dev.port, "/");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(body.contains("<h1>Newer</h1>"), "{body}");

    assert!(tab.next().starts_with("event: reload\n"));
    let (_, body) = get(dev.port, "/");
    assert!(body.contains("<h1>Newer</h1>"), "{body}");
}

#[test]
fn public_files_are_served_live_and_an_edit_reloads_without_a_build() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "statics");
    add_public_files(&app);
    let dev = Dev::start(&app);
    assert_serves_public_files(dev.port, "User-agent: *\n");

    let tab = EventStream::open(dev.port, EVENTS_PATH);
    std::fs::write(app.join("public/robots.txt"), "User-agent: edited\n").unwrap();
    // A rebuild would print "Compiling" before its reload; a `public/` change
    // only reloads.
    let line = dev.wait_for_line(|l| l.contains("Compiling") || l.contains("public/"));
    assert!(
        !line.contains("Compiling"),
        "a public/ edit started a build: {line}"
    );
    assert!(tab.next().starts_with("event: reload\n"));

    let (head, body) = get(dev.port, "/robots.txt");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert_eq!(body, "User-agent: edited\n");
}

#[test]
fn a_public_folder_created_while_dev_runs_is_served_and_watched() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "new_public");
    let dev = Dev::start(&app);
    let (head, _) = get(dev.port, "/logo.png");
    assert!(head.starts_with("HTTP/1.1 404"), "{head}");

    // A new `public/` rebuilds, so build.rs checks the pages against it.
    std::fs::create_dir(app.join("public")).unwrap();
    std::fs::write(app.join("public/logo.png"), b"\x89PNG").unwrap();
    dev.wait_for_line(|l| l.contains("Compiled in"));
    let (head, body) = get_bytes(dev.port, "/logo.png");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert_eq!(body, b"\x89PNG");

    // It's watched from now on: an edit in it reloads open tabs.
    let tab = EventStream::open(dev.port, EVENTS_PATH);
    std::fs::write(app.join("public/robots.txt"), "User-agent: *\n").unwrap();
    let line = dev.wait_for_line(|l| l.contains("Compiling") || l.contains("public/"));
    assert!(
        !line.contains("Compiling"),
        "a public/ edit started a build: {line}"
    );
    assert!(tab.next().starts_with("event: reload\n"));
}

#[test]
fn a_public_folder_created_while_dev_runs_is_checked_against_the_pages() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path(), "clashing_public");
    std::fs::create_dir_all(app.join("app/about")).unwrap();
    std::fs::write(
        app.join("app/about/page.rs"),
        "use next::{View, rsx};\n\npub fn page() -> impl View {\n    rsx! { h1 { \"About\" } }\n}\n",
    )
    .unwrap();
    let dev = Dev::start(&app);

    std::fs::create_dir(app.join("public")).unwrap();
    std::fs::write(app.join("public/about"), "a file").unwrap();
    dev.wait_for_line(|l| l.contains("Compiling"));
    let (head, body) = get(dev.port, "/");
    assert!(head.starts_with("HTTP/1.1 500"), "{head}");
    assert!(body.contains("both serve `/about`"), "{body}");
}
