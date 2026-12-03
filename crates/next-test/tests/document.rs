//! The parsed document: attribute queries and a normalised, stable `Display`.

use next_test::Document;

#[test]
fn attr_reads_the_first_matched_elements_attribute() {
    let doc = Document::parse(
        r#"<!DOCTYPE html><html><body>
            <a class="nav" href="/one">One</a>
            <a class="nav" href="/two">Two</a>
            <input type="checkbox" checked>
        </body></html>"#,
    );
    assert_eq!(doc.select("a.nav").attr("href"), Some("/one"));
    assert_eq!(doc.select("a.nav").attr("title"), None);
    assert_eq!(doc.select("input").attr("checked"), Some(""));
    assert_eq!(doc.select("p").attr("id"), None);
}

#[test]
fn documents_that_differ_only_in_whitespace_and_attribute_order_display_the_same() {
    let compact = Document::parse(
        r#"<!DOCTYPE html><html lang="en"><head><title>Hi</title></head><body><main id="m" class="c"><h1>Hello   world</h1><p>One <b>two</b></p><input type="checkbox" checked></main></body></html>"#,
    );
    let spread = Document::parse(
        r#"<!DOCTYPE html>
        <html lang="en">
          <head>
            <title> Hi </title>
          </head>
          <body>
            <main class="c" id="m">
              <h1>
                Hello
                world
              </h1>
              <p>One   <b>two</b>  </p>
              <input checked type="checkbox">
            </main>
          </body>
        </html>"#,
    );
    assert_eq!(compact.to_string(), spread.to_string());
}

#[test]
fn display_is_indented_one_node_per_line_with_sorted_attributes() {
    let doc = Document::parse(
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>Hi</title></head><body><main id="m" class="c"><h1>Hello &amp; welcome</h1><p title="a &quot;b&quot;">One <b>two</b></p><input type="checkbox" checked><div></div></main></body></html>"#,
    );
    assert_eq!(
        doc.to_string(),
        r#"<!DOCTYPE html>
<html lang="en">
  <head>
    <meta charset="utf-8">
    <title>Hi</title>
  </head>
  <body>
    <main class="c" id="m">
      <h1>Hello &amp; welcome</h1>
      <p title="a &quot;b&quot;">
        One
        <b>two</b>
      </p>
      <input checked type="checkbox">
      <div></div>
    </main>
  </body>
</html>
"#
    );
}

#[test]
fn display_keeps_whitespace_inside_pre() {
    let doc = Document::parse("<pre>  a\n   b </pre>");
    assert!(doc.to_string().contains("<pre>  a\n   b </pre>"), "{doc}");
}

#[test]
fn display_differs_when_text_differs() {
    let a = Document::parse("<p>Hello world</p>");
    let b = Document::parse("<p>Hello  there</p>");
    assert_ne!(a.to_string(), b.to_string());
}
