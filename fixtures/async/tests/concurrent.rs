//! Async layouts, pages and components run concurrently inside the one
//! request future, and the document is still written in order.
//!
//! These tests drive the request by hand on a bare executor, with no async
//! runtime at all: a request that tried to spawn, or that needed a runtime's
//! timers, couldn't finish here.

mod common;

use std::time::Duration;

use common::{InFlight, START_MS};

#[test]
fn a_layout_a_page_and_a_nested_component_finish_after_one_advance_covering_the_longest_sleep() {
    // `/nested`: the root layout sleeps 30ms, the page 20ms and an async
    // component in the nested layout 40ms. In sequence that's 90ms.
    let app = next_test::app!();
    let mut req = InFlight::get(&app, "/nested");

    app.clock().advance(Duration::from_millis(40));
    let res = req.run().expect("still waiting after advancing 40ms");

    assert_eq!(res.status(), 200);
    let doc = res.html();
    assert_eq!(doc.select("title").text(), "Async");
    assert_eq!(doc.select("section.nested > main > h1").text(), "Nested");
    assert_eq!(
        doc.select("section.nested > aside li.delayed").text(),
        "nested component"
    );
}

#[test]
fn a_nested_async_component_reads_the_platform_after_it_awaits() {
    let app = next_test::app!();
    let mut req = InFlight::get(&app, "/nested");
    app.clock().advance(Duration::from_millis(40));
    let doc = req.run().expect("still waiting").html();

    // The component read the Clock after its sleep, so it saw the advance.
    let now = START_MS + 40;
    assert_eq!(
        doc.select("aside li.delayed").attr("data-now"),
        Some(now.to_string().as_str())
    );
}

#[test]
fn the_document_is_in_order_whatever_order_its_parts_finish_in() {
    // `/`: the page finishes at 20ms, then its components at 25 (third),
    // 35 (second) and 45 (first); the root layout finishes at 30ms, between
    // them.
    let app = next_test::app!();
    let mut req = InFlight::get(&app, "/");
    for ms in [20, 5, 5, 10, 10] {
        assert!(req.run().is_none(), "finished early");
        app.clock().advance(Duration::from_millis(ms));
    }
    let res = req.run().expect("still waiting after 50ms");

    let text = res.text();
    let at = |needle: &str| {
        text.find(needle)
            .unwrap_or_else(|| panic!("no `{needle}` in {text}"))
    };
    assert!(text.starts_with("<!DOCTYPE html><html"), "{text}");
    assert!(at("<header>") < at("<main>"), "{text}");
    assert!(at("</main>") < at("<footer>"), "{text}");
    let doc = res.html();
    for (n, label) in ["first", "second", "third"].into_iter().enumerate() {
        let li = format!("main li.delayed:nth-child({})", n + 1);
        assert_eq!(doc.select(&li).text(), label);
    }
}

#[test]
fn the_request_future_is_send() {
    fn assert_send<T: Send>(_: &T) {}
    let app = next_test::app!();
    assert_send(&app.get("/"));
}
