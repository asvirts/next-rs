//! Async parts that fail: the page is the built-in 500, showing the first
//! failure in document order, whatever order the parts failed in.

mod common;

use std::time::Duration;

use common::InFlight;

#[test]
fn the_first_failure_in_document_order_is_the_one_shown() {
    // `/failing`: the page's components start at 1ms; the second fails at
    // 6ms, the first at 21ms, and the root layout finishes at 30ms.
    let app = next_test::app!();
    let mut req = InFlight::get(&app, "/failing");
    for ms in [1, 5, 15] {
        app.clock().advance(Duration::from_millis(ms));
        assert!(req.run().is_none(), "finished before the root layout");
    }
    app.clock().advance(Duration::from_millis(9));
    let res = req.run().expect("still waiting after 30ms");

    assert_eq!(res.status(), 500, "{}", res.text());
    let shown = res.html().select("pre").text();
    assert!(shown.contains("the first component failed"), "{shown:?}");
    assert!(!shown.contains("the second component failed"), "{shown:?}");
    assert!(!res.text().contains("never shown"), "{}", res.text());
}
