//! What `metadata` returning NotFound, a Redirect or a failure does: as the
//! page or layout that exports it would, before the Shell is sent. Boundary
//! pages get the metadata of the layouts around them.

mod common;

use std::time::Duration;

use common::InFlight;
use next_test::{Document, TestResponse};

fn robots(doc: &Document) -> Option<&str> {
    doc.select(r#"head > meta[name="robots"]"#).attr("content")
}

/// Asserts that `res` is the root not_found.rs inside the root layout, with
/// a 404, the root layout's metadata and `noindex`.
fn assert_root_not_found(res: &TestResponse) {
    assert_eq!(res.status(), 404, "{}", res.text());
    let doc = res.html();
    assert_eq!(doc.select("div.root-not-found").len(), 1, "{doc}");
    assert_eq!(doc.select("head > title").text(), "Acme", "{doc}");
    assert_eq!(robots(&doc), Some("noindex, follow"), "{doc}");
    assert_eq!(doc.select(r#"meta[name="robots"]"#).len(), 1, "{doc}");
    assert_eq!(
        doc.select(r#"head > meta[name="description"]"#)
            .attr("content"),
        Some("Acme makes things.")
    );
}

#[test]
fn not_found_from_metadata_gives_a_real_404_with_the_layouts_title_and_noindex() {
    let app = next_test::app!();
    let mut req = InFlight::get(&app, "/blog/missing");
    app.clock().advance(Duration::from_millis(30));
    let res = req.run().expect("still waiting after 30ms");

    assert_root_not_found(&res);
    assert!(res.html().select("article").is_empty());
}

#[next_test::test]
async fn an_unmatched_url_gets_the_root_layouts_metadata_and_noindex() {
    assert_root_not_found(&next_test::app!().get("/no-such-page").await);
}

#[next_test::test]
async fn not_found_from_a_layouts_metadata_goes_to_the_not_found_rs_above_the_layout() {
    let res = next_test::app!().get("/shop").await;

    assert_root_not_found(&res);
    let doc = res.html();
    assert!(doc.select("section.shop").is_empty(), "{doc}");
    // The shop page's own title never applies.
    assert!(!res.text().contains("Shop"), "{doc}");
}

#[next_test::test]
async fn not_found_from_metadata_below_a_loading_state_is_in_the_shell_with_a_404() {
    // `/feed/gone`'s page sleeps 50ms, but its `metadata` returns NotFound
    // at once, so nothing waits for the page.
    let res = next_test::app!().get("/feed/gone").await;

    assert_eq!(res.status(), 404, "{}", res.text());
    let doc = res.html();
    assert_eq!(doc.select("div.feed-not-found").text(), "No such feed.");
    assert!(doc.select("p.loading").is_empty(), "{doc}");
    assert_eq!(robots(&doc), Some("noindex, follow"));
}

#[next_test::test]
async fn a_failing_metadata_goes_to_the_error_rs_with_the_layouts_metadata() {
    let res = next_test::app!().get("/broken").await;

    assert_eq!(res.status(), 500, "{}", res.text());
    let doc = res.html();
    assert_eq!(
        doc.select("div.root-error").text(),
        "invalid digit found in string"
    );
    assert!(doc.select("h1").is_empty(), "{doc}");
    assert_eq!(doc.select("head > title").text(), "Acme", "{doc}");
    assert_eq!(robots(&doc), Some("index, follow"), "{doc}");
}

#[next_test::test]
async fn a_redirect_from_metadata_redirects() {
    let res = next_test::app!().get("/moved").await;

    assert_eq!(res.status(), 307);
    assert_eq!(res.headers()["location"], "/about");
}
