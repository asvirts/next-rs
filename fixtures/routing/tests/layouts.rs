//! Pages render inside every layout above them, from the root down.

#[next_test::test]
async fn a_nested_page_renders_inside_its_layouts_in_order() {
    let res = next_test::app!().get("/docs/getting-started").await;

    assert_eq!(res.status(), 200);
    assert!(res.text().starts_with("<!DOCTYPE html>"), "{}", res.text());
    let doc = res.html();
    assert_eq!(doc.select("title").text(), "Site");
    assert_eq!(doc.select("body.site > div.docs > nav").text(), "Docs menu");
    assert_eq!(
        doc.select("body.site > div.docs > main > h1").text(),
        "Getting started"
    );
}

#[next_test::test]
async fn a_layout_wraps_the_page_in_its_own_folder() {
    let doc = next_test::app!().get("/docs").await.html();
    assert_eq!(
        doc.select("body.site > div.docs > main > h1").text(),
        "Docs"
    );
}

#[next_test::test]
async fn a_page_outside_a_nested_layout_gets_only_the_root_layout() {
    let doc = next_test::app!().get("/about").await.html();
    assert_eq!(doc.select("body.site > main > h1").text(), "About");
    assert!(doc.select("div.docs").is_empty());
}

#[next_test::test]
async fn a_route_group_adds_nothing_to_the_url() {
    let res = next_test::app!().get("/").await;
    assert_eq!(res.status(), 200);
    assert_eq!(
        res.html().select("body.site > main > h1").text(),
        "Hello, home"
    );
}

#[next_test::test]
async fn a_route_group_with_its_own_root_layout_renders_under_it() {
    let res = next_test::app!().get("/cart").await;

    assert_eq!(res.status(), 200);
    let doc = res.html();
    assert_eq!(doc.select("title").text(), "Shop");
    assert_eq!(doc.select("body.shop > main > h1").text(), "Cart");
    assert!(doc.select("body.site").is_empty());
}

#[next_test::test]
async fn a_page_imports_a_helper_from_a_sibling_file() {
    let doc = next_test::app!().get("/about").await.html();
    assert_eq!(doc.select("li").text(), "AdaGrace");
}

#[next_test::test]
async fn a_page_imports_a_helper_from_a_private_folder() {
    let doc = next_test::app!().get("/cart").await.html();
    assert_eq!(doc.select("main > p").text(), "Hello, shopper");
}

#[next_test::test]
async fn a_private_folder_is_not_routed() {
    let res = next_test::app!().get("/_components").await;
    assert_eq!(res.status(), 404);
}
