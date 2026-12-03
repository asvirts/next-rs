//! Dynamic Segments hand their values to pages and layouts through `Params`.

#[next_test::test]
async fn a_dynamic_page_renders_its_param() {
    let res = next_test::app!().get("/blog/hello").await;

    assert_eq!(res.status(), 200);
    let doc = res.html();
    assert_eq!(doc.select("main > h1").text(), "Post");
    assert_eq!(doc.select("main > p").text(), "hello");
}

#[next_test::test]
async fn a_param_reaches_the_page_percent_decoded() {
    let doc = next_test::app!()
        .get("/blog/caf%C3%A9%20au%20lait%2F2")
        .await
        .html();
    assert_eq!(doc.select("main > p").text(), "café au lait/2");
}

#[next_test::test]
async fn a_catch_all_page_gets_every_segment_it_matched() {
    let res = next_test::app!().get("/docs/guide/caf%C3%A9/install").await;

    assert_eq!(res.status(), 200);
    let doc = res.html();
    assert_eq!(doc.select("main > h1").text(), "Docs");
    assert_eq!(doc.select("main > p").text(), "guide|café|install");
}

#[next_test::test]
async fn a_catch_all_page_matches_a_single_segment() {
    let doc = next_test::app!().get("/docs/guide").await.html();
    assert_eq!(doc.select("main > p").text(), "guide");
}

#[next_test::test]
async fn a_catch_all_does_not_match_its_bare_parent_path() {
    assert_eq!(next_test::app!().get("/docs").await.status(), 404);
}

#[next_test::test]
async fn an_optional_catch_all_matches_its_bare_parent_path_with_no_segments() {
    let res = next_test::app!().get("/shop").await;

    assert_eq!(res.status(), 200);
    let doc = res.html();
    assert_eq!(doc.select("main > h1").text(), "Shop");
    assert_eq!(doc.select("main > p").text(), "0 ");
}

#[next_test::test]
async fn an_optional_catch_all_gets_every_segment_it_matched() {
    let doc = next_test::app!().get("/shop/shoes/red").await.html();
    assert_eq!(doc.select("main > p").text(), "2 shoes|red");
}
