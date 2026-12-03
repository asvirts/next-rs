//! The basic fixture, driven through TestApp.

#[next_test::test]
async fn renders_the_home_page_inside_the_root_layout() {
    let app = next_test::app!();
    let res = app.get("/").await;

    assert_eq!(res.status(), 200);
    assert_eq!(res.headers()["content-type"], "text/html; charset=utf-8");
    assert!(
        res.text().starts_with("<!DOCTYPE html><html lang=\"en\">"),
        "{}",
        res.text()
    );

    let doc = res.html();
    assert_eq!(doc.select("title").text(), "Fixture");
    assert_eq!(
        doc.select("body.root > main > h1").text(),
        "Hello from next.rs"
    );
    assert_eq!(doc.select("#count").text(), "3 items");
}

#[next_test::test]
async fn escapes_text_and_attribute_values() {
    let res = next_test::app!().get("/").await;

    assert!(!res.text().contains("<script>"), "{}", res.text());
    assert!(
        res.text()
            .contains(r#"<p id="greeting" title="&lt;script&gt;alert(1)&lt;/script&gt;">"#),
        "{}",
        res.text()
    );
    assert_eq!(
        res.html().select("#greeting").text(),
        "Hello, <script>alert(1)</script>"
    );
}

#[next_test::test]
async fn writes_void_and_boolean_attributes() {
    let res = next_test::app!().get("/").await;

    assert!(
        res.text().contains(r#"<input type="checkbox" checked>"#),
        "{}",
        res.text()
    );
    assert!(!res.text().contains("</input>"));
}

#[next_test::test]
async fn an_unknown_path_is_a_404() {
    let res = next_test::app!().get("/nope").await;
    assert_eq!(res.status(), 404);
}
