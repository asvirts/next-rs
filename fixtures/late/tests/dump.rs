//! Saves the final document `TestApp` sees for each page the CLI tests
//! compare a browser's DOM against, into the folder named by
//! `NEXT_RS_DOC_OUT`: `/widgets` as `widgets.html`, and so on, with each
//! outcome late. Without it set, this does nothing.

mod common;

use std::path::Path;
use std::time::Duration;

#[test]
fn dump_pages() {
    let Ok(out) = std::env::var("NEXT_RS_DOC_OUT") else {
        return;
    };
    for (path, file) in [
        ("/posts/draft", "draft.html"),
        ("/widgets", "widgets.html"),
        ("/scores/live", "live.html"),
        ("/crash", "crash.html"),
        ("/away", "away.html"),
        ("/hello/zo%C3%AB%20&%20co", "hello.html"),
    ] {
        // As a browser would, it gets each chunk on its own.
        let res = common::get_stepping(&next_test::app!(), path, Duration::from_millis(1));
        std::fs::write(Path::new(&out).join(file), res.text()).unwrap();
    }
}
