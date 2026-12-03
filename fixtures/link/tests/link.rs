//! `Link` renders a plain anchor whose `href` is a Route's or an `Href`'s
//! encoded URL.

#[next_test::test]
async fn a_link_to_a_static_route_renders_its_path() {
    let doc = next_test::app!().get("/").await.html();
    assert_eq!(doc.select("a#about").attr("href"), Some("/about"));
}

#[next_test::test]
async fn a_link_to_a_dynamic_route_percent_encodes_its_params() {
    let doc = next_test::app!().get("/").await.html();
    assert_eq!(
        doc.select("a#post").attr("href"),
        Some("/blog/caf%C3%A9%20&%20cr%C3%AApes%2F2")
    );
}

#[next_test::test]
async fn a_link_to_an_href_keeps_its_query_and_hash() {
    let doc = next_test::app!().get("/").await.html();
    assert_eq!(
        doc.select("a#search").attr("href"),
        Some("/search?q=rust+%26+wasm&page=2#results")
    );
}

#[next_test::test]
async fn following_each_link_reaches_the_linked_page() {
    let app = next_test::app!();
    let home = app.get("/").await.html();
    for (link, heading) in [
        ("a#about", "About"),
        ("a#post", "café & crêpes/2"),
        ("a#search", "Search"),
    ] {
        let href = home.select(link).attr("href").expect(link);
        let res = app.get(href).await;
        assert_eq!(res.status(), 200, "{href}");
        assert_eq!(res.html().select("h1").text(), heading, "{href}");
    }
}
