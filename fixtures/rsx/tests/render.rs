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
