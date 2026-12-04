//! Saves the final document `TestApp` sees for each page the CLI tests
//! compare a browser's DOM against, into the folder named by
//! `NEXT_RS_DOC_OUT`: `/` as `index.html`, `/nested` as `nested.html`, and
//! so on. Without it set, this does nothing.

mod common;

use std::path::Path;
use std::time::Duration;

#[test]
fn dump_pages() {
    let Ok(out) = std::env::var("NEXT_RS_DOC_OUT") else {
        return;
    };
    for (path, file) in [
        ("/", "index.html"),
        ("/nested", "nested.html"),
        ("/staged", "staged.html"),
        ("/dashboard", "dashboard.html"),
    ] {
        // As a browser would, it gets every boundary as its own chunk.
        let res = common::get_stepping(&next_test::app!(), path, Duration::from_millis(1));
        std::fs::write(Path::new(&out).join(file), res.text()).unwrap();
    }
}
