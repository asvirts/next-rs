//! The rsx fixture: a page built from components and every control-flow form,
//! driven through TestApp.

#[next_test::test]
async fn escapes_text_and_attribute_values_but_not_dangerous_inner_html() {
    let res = next_test::app!().get("/").await;
    let text = res.text();

    assert!(
        text.contains(
            r#"<p id="text" title="&lt;b&gt;&quot;Tom&quot; &amp; &#39;Jerry&#39;&lt;/b&gt;">&lt;b&gt;"Tom" &amp; 'Jerry'&lt;/b&gt;</p>"#
        ),
        "{text}"
    );
    assert!(
        text.contains(r#"<p id="format">Hi &lt;b&gt;"Tom" &amp; 'Jerry'&lt;/b&gt;!</p>"#),
        "{text}"
    );
    assert!(
        text.contains(r#"<div id="raw"><em>trusted</em></div>"#),
        "{text}"
    );
}

#[next_test::test]
async fn format_strings_read_fields_and_method_calls() {
    let res = next_test::app!().get("/").await;
    let text = res.text();

    assert!(
        text.contains(r#"<p id="fields" title="Ada&#39;s posts">Ada has 2 posts</p>"#),
        "{text}"
    );
    assert!(
        text.contains(r#"<p id="specs">2.50 {braces} ["one", "two"]</p>"#),
        "{text}"
    );
}

#[next_test::test]
async fn void_elements_have_no_closing_tag() {
    let res = next_test::app!().get("/").await;
    let text = res.text();

    assert!(
        text.contains(r#"<section id="void"><br><img src="/a.png" alt=""></section>"#),
        "{text}"
    );
}

#[next_test::test]
async fn renders_inline_if_if_let_for_and_match() {
    let res = next_test::app!().get("/").await;
    let doc = res.html();

    assert_eq!(doc.select("#control-flow #some").text(), "Some to do");
    assert!(
        doc.select("#empty, #busy, #never").is_empty(),
        "{}",
        res.text()
    );
    assert_eq!(doc.select("#featured").text(), "Featured: rsx");
    assert_eq!(doc.select("#missing").text(), "Nothing featured");
    assert_eq!(
        doc.select("#todos > li").text(),
        "Write testsMake them pass"
    );
    assert_eq!(doc.select("#todos > li#todo-2").text(), "Make them pass");
    assert_eq!(doc.select("#remaining").text(), "2 items left");
}

#[next_test::test]
async fn key_is_accepted_and_not_written() {
    let res = next_test::app!().get("/").await;

    assert!(!res.text().contains("key="), "{}", res.text());
}
