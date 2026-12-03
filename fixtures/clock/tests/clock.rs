//! The Test Platform's Clock, seen through a page that prints the time.

use std::time::Duration;

/// 2026-01-01T00:00:00Z, the instant the Test Clock starts at, in seconds.
const START: &str = "1767225600";

#[next_test::test]
async fn the_page_prints_the_fixed_start_instant_then_the_advanced_one() {
    let app = next_test::app!();
    assert_eq!(app.get("/").await.html().select("#now").text(), START);

    app.clock().advance(Duration::from_secs(90));
    assert_eq!(
        app.get("/").await.html().select("#now").text(),
        "1767225690"
    );
}
