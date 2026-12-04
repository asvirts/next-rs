//! A browser reads the head the framework writes from the `metadata`
//! exports as a head: the title, the Open Graph tags and the canonical link
//! stay in `head`, on a page sent whole and on one streamed past a slow
//! `metadata` and a `loading.rs`.

mod common;

use common::{Start, browser_dom, chrome, fixture};
use next_test::Document;

#[test]
fn a_browser_keeps_the_metadata_tags_in_head() {
    let Some(chrome) = chrome() else {
        eprintln!("skipped: no Chrome found; set CHROME to run it");
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    let profile = tmp.path().join("chrome");
    let server = Start::run(&fixture("metadata"));

    // An async `metadata` that titles the page from its post.
    let dom = browser_dom(&chrome, &profile, &server, "/blog/hello");
    let doc = Document::parse(&dom);
    assert_eq!(
        doc.select("head > title").text(),
        "Hello, world | Acme",
        "{dom}"
    );
    assert_eq!(doc.select("title").len(), 1, "{dom}");
    assert_eq!(doc.select("head > meta[charset]").len(), 1, "{dom}");
    assert_eq!(
        doc.select(r#"head > link[rel="canonical"]"#).attr("href"),
        Some("https://acme.test/blog/hello"),
        "{dom}"
    );
    assert_eq!(
        doc.select(r#"head > meta[property="og:image"]"#)
            .attr("content"),
        Some("https://acme.test/og/hello.png"),
        "{dom}"
    );
    assert_eq!(doc.select("body meta, body link").len(), 0, "{dom}");

    // A page whose Shell carries its `loading.rs`, with its content swapped
    // in after.
    let dom = browser_dom(&chrome, &profile, &server, "/feed");
    let doc = Document::parse(&dom);
    assert_eq!(doc.select("head > title").text(), "Feed | Acme", "{dom}");
    assert_eq!(doc.select("h1").text(), "Feed", "{dom}");
    assert_eq!(doc.select("p.loading").len(), 0, "{dom}");
    assert_eq!(doc.select("body meta, body link").len(), 0, "{dom}");
}
