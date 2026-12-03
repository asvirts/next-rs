//! Dynamic Segments hand their values to pages and layouts through `Params`.

#[next_test::test]
async fn a_dynamic_page_renders_its_param() {
    let res = next_test::app!().get("/blog/hello").await;

    assert_eq!(res.status(), 200);
    assert_eq!(res.html().select("main > h1").text(), "Post hello");
}
