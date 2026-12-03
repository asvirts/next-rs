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
