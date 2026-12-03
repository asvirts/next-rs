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

#[next_test::test]
async fn components_take_each_prop_kind_and_children() {
    let res = next_test::app!().get("/").await;
    let doc = res.html();
    let text = res.text();

    // Plain, into and optional (passed) props, children and an optional view.
    assert_eq!(
        doc.select("#components > section.card:first-child > h2")
            .text(),
        "Todos"
    );
    assert_eq!(doc.select("section.card:first-child .count").text(), "2");
    assert_eq!(
        doc.select("section.card:first-child .subtitle").text(),
        "today"
    );
    assert_eq!(
        doc.select("section.card:first-child .body > span.badge")
            .text(),
        "newhot"
    );
    assert_eq!(
        doc.select("section.card:first-child > footer > a[href='/all']")
            .text(),
        "All todos"
    );
    // `default = 2` and `default` when omitted.
    assert!(
        text.contains(r#"<section class="card" data-level="2"><h2>Todos</h2>"#),
        "{text}"
    );
    assert!(text.contains(r#"<p class="tags"></p>"#), "{text}");

    // A component called by path, with no props.
    assert!(
        text.contains(r#"</section><hr class="divider"><section"#),
        "{text}"
    );

    // Optional (omitted) props, a passed default prop, and no children.
    assert!(
        text.contains(
            r#"<section class="card compact" data-level="3"><h2>Empty</h2><p class="count">0</p><p class="tags">a,b</p><div class="body"></div></section>"#
        ),
        "{text}"
    );
}

#[next_test::test]
async fn the_whole_page_matches_its_snapshot() {
    let res = next_test::app!().get("/").await;

    assert_eq!(res.status(), 200);
    // One tag per line, so the snapshot reads and diffs well. Switch to the
    // normalised `res.html()` once `Document` implements `Display` (#50).
    insta::assert_snapshot!(res.text().replace("><", ">\n<"));
}
