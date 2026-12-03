//! When several pages match a URL, the most specific wins, as in Next: a
//! static Segment, then `[x]`, then `[...x]`, then `[[...x]]`.

async fn heading(path: &str) -> String {
    let res = next_test::app!().get(path).await;
    assert_eq!(res.status(), 200, "{path}");
    res.html().select("main > h1").text()
}

#[next_test::test]
async fn a_static_sibling_beats_a_dynamic_segment() {
    assert_eq!(heading("/blog/new").await, "New post");
}

#[next_test::test]
async fn a_dynamic_segment_beats_a_catch_all_sibling() {
    assert_eq!(heading("/blog/hello").await, "Post");
}

#[next_test::test]
async fn a_catch_all_takes_what_a_dynamic_sibling_cannot_match() {
    assert_eq!(heading("/blog/2024/hello").await, "Blog archive");
}

#[next_test::test]
async fn a_dynamic_segment_beats_an_optional_catch_all_sibling() {
    assert_eq!(heading("/shop/shoes").await, "Item");
}

#[next_test::test]
async fn an_optional_catch_all_takes_what_a_dynamic_sibling_cannot_match() {
    assert_eq!(heading("/shop/shoes/red").await, "Shop");
}
