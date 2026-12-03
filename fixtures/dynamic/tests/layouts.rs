//! A layout can take its own Segment's `Params`, holding every param from
//! the root down to it.

#[next_test::test]
async fn a_layout_receives_its_own_segments_params() {
    let doc = next_test::app!().get("/blog/hello").await.html();
    assert_eq!(doc.select("article").attr("data-slug"), Some("hello"));
    assert_eq!(doc.select("article > main > p").text(), "hello");
}

#[next_test::test]
async fn a_layout_wraps_pages_below_it_with_its_params() {
    let doc = next_test::app!()
        .get("/blog/hello%20world/comments")
        .await
        .html();
    assert_eq!(doc.select("article").attr("data-slug"), Some("hello world"));
    assert_eq!(doc.select("article > main > h1").text(), "Comments");
}
