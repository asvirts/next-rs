//! What a page's `<head>` gets from the `metadata` its layouts and page
//! export: merged from the root layout down, with title templates, the
//! Open Graph and Twitter tags, Route-typed URLs made absolute, and the
//! charset and viewport tags every page gets.

mod common;

use std::time::Duration;

use common::InFlight;
use next_test::Document;

/// The `content` of the `meta` in `head` whose `attr` is `value`.
fn meta<'a>(doc: &'a Document, attr: &str, value: &str) -> Option<&'a str> {
    doc.select(&format!(r#"head > meta[{attr}="{value}"]"#))
        .attr("content")
}

fn name<'a>(doc: &'a Document, value: &str) -> Option<&'a str> {
    meta(doc, "name", value)
}

fn property<'a>(doc: &'a Document, value: &str) -> Option<&'a str> {
    meta(doc, "property", value)
}

#[next_test::test]
async fn a_layouts_title_template_applies_to_a_page_below_it() {
    let doc = next_test::app!().get("/about").await.html();

    assert_eq!(doc.select("head > title").text(), "About | Acme", "{doc}");
    assert_eq!(doc.select("title").len(), 1, "{doc}");
}

#[next_test::test]
async fn a_page_with_no_title_gets_the_templates_default() {
    let doc = next_test::app!().get("/").await.html();

    assert_eq!(doc.select("head > title").text(), "Acme", "{doc}");
}

#[next_test::test]
async fn an_absolute_title_skips_the_template() {
    let doc = next_test::app!().get("/legal").await.html();

    assert_eq!(doc.select("head > title").text(), "Legal notices", "{doc}");
}

#[next_test::test]
async fn a_layouts_template_skips_its_own_segments_page_and_applies_below_it() {
    let app = next_test::app!();

    let overview = app.get("/docs").await.html();
    let install = app.get("/docs/install").await.html();

    assert_eq!(
        overview.select("title").text(),
        "Overview | Acme",
        "{overview}"
    );
    assert_eq!(
        install.select("title").text(),
        "Install · Docs",
        "{install}"
    );
}

#[next_test::test]
async fn a_plain_title_in_a_layout_between_leaves_no_template_below_it() {
    let doc = next_test::app!().get("/team/people").await.html();

    assert_eq!(doc.select("title").text(), "People", "{doc}");
}

#[next_test::test]
async fn every_page_gets_a_charset_and_the_default_viewport() {
    let doc = next_test::app!().get("/").await.html();

    assert_eq!(
        doc.select(r#"head > meta[charset]"#).attr("charset"),
        Some("utf-8")
    );
    assert_eq!(doc.select("meta[charset]").len(), 1, "{doc}");
    assert_eq!(
        name(&doc, "viewport"),
        Some("width=device-width, initial-scale=1"),
        "{doc}"
    );
}

#[next_test::test]
async fn fields_merge_from_the_root_layout_down_and_are_written_with_nexts_names() {
    let doc = next_test::app!().get("/about").await.html();

    assert_eq!(
        name(&doc, "description"),
        Some("Acme makes things."),
        "{doc}"
    );
    assert_eq!(name(&doc, "application-name"), Some("Acme"));
    assert_eq!(name(&doc, "keywords"), Some("acme,things"));
    assert_eq!(name(&doc, "author"), Some("Ada"));
    assert_eq!(
        doc.select(r#"head > link[rel="author"]"#).attr("href"),
        Some("https://ada.test")
    );
    assert_eq!(name(&doc, "robots"), Some("index, follow"));
    assert_eq!(name(&doc, "theme"), Some("dark"));
}

#[next_test::test]
async fn open_graph_and_twitter_fall_back_to_the_title_and_description() {
    let doc = next_test::app!().get("/about").await.html();

    assert_eq!(property(&doc, "og:title"), Some("About | Acme"), "{doc}");
    assert_eq!(property(&doc, "og:description"), Some("Acme makes things."));
    assert_eq!(property(&doc, "og:site_name"), Some("Acme"));
    assert_eq!(property(&doc, "og:type"), Some("website"));
    assert_eq!(name(&doc, "twitter:card"), Some("summary"));
    assert_eq!(name(&doc, "twitter:title"), Some("About | Acme"));
    assert_eq!(
        name(&doc, "twitter:description"),
        Some("Acme makes things.")
    );
}

/// GETs `/blog/hello`, whose page and `metadata` each sleep 30ms.
fn hello(app: &next_test::TestApp) -> Document {
    let mut req = InFlight::get(app, "/blog/hello");
    app.clock().advance(Duration::from_millis(30));
    req.run().expect("still waiting after 30ms").html()
}

#[test]
fn an_async_metadata_with_params_titles_a_post_from_its_data() {
    let doc = hello(&next_test::app!());

    assert_eq!(doc.select("title").text(), "Hello, world | Acme", "{doc}");
    assert_eq!(name(&doc, "description"), Some("The first post."));
    assert_eq!(doc.select("article > h1").text(), "Hello, world");
}

#[test]
fn a_route_canonical_and_open_graph_url_are_absolute_against_the_metadata_base() {
    let doc = hello(&next_test::app!());

    assert_eq!(
        doc.select(r#"head > link[rel="canonical"]"#).attr("href"),
        Some("https://acme.test/blog/hello"),
        "{doc}"
    );
    assert_eq!(
        property(&doc, "og:url"),
        Some("https://acme.test/blog/hello")
    );
    assert_eq!(
        property(&doc, "og:image"),
        Some("https://acme.test/og/hello.png")
    );
    assert_eq!(property(&doc, "og:image:alt"), Some("A wave"));
}

#[test]
fn a_childs_open_graph_replaces_its_parents_whole() {
    let doc = hello(&next_test::app!());

    assert_eq!(property(&doc, "og:type"), Some("article"), "{doc}");
    // The root layout's site name went with the rest of its Open Graph.
    assert_eq!(property(&doc, "og:site_name"), None, "{doc}");
    assert_eq!(property(&doc, "og:title"), Some("Hello, world | Acme"));
}

#[test]
fn twitter_takes_what_it_doesnt_set_from_open_graph() {
    let doc = hello(&next_test::app!());

    assert_eq!(
        name(&doc, "twitter:card"),
        Some("summary_large_image"),
        "{doc}"
    );
    assert_eq!(name(&doc, "twitter:creator"), Some("@ada"));
    assert_eq!(name(&doc, "twitter:title"), Some("Hello, world | Acme"));
    assert_eq!(
        name(&doc, "twitter:image"),
        Some("https://acme.test/og/hello.png")
    );
}

#[test]
fn metadata_runs_concurrently_with_the_page() {
    // The page and its `metadata` each sleep 30ms: one 30ms advance
    // finishes both only if they overlap.
    let app = next_test::app!();
    let mut req = InFlight::get(&app, "/blog/hello");

    app.clock().advance(Duration::from_millis(29));
    assert!(req.run().is_none(), "finished before either sleep did");
    app.clock().advance(Duration::from_millis(1));
    let res = req.run().expect("the sleeps ran one after the other");

    assert_eq!(res.status(), 200);
}

#[test]
fn the_shell_waits_for_a_slow_metadata_and_carries_its_tags() {
    // `/feed`: its `metadata` sleeps 20ms and its page, below a loading
    // state, 50ms.
    let app = next_test::app!();
    let mut req = InFlight::open(&app, "/feed");

    app.clock().advance(Duration::from_millis(20));
    let mut res = req.run().expect("the Shell waited past its metadata");
    assert_eq!(res.status(), 200);
    let shell = Document::parse(&common::frame(&mut res));
    assert_eq!(shell.select("title").text(), "Feed | Acme", "{shell}");
    assert_eq!(shell.select("p.loading").text(), "Loading feed…", "{shell}");
    assert!(shell.select("h1").is_empty(), "{shell}");
}
