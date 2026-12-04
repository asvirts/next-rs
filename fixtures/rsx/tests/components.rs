//! `next_test::render` renders one component, or any view, on its own, with
//! no app and no request.

use fixture_rsx::components::{Badge, Card, Divider};
use next::{View, component, rsx};

#[next_test::test]
async fn renders_a_component_on_its_own() {
    let doc = next_test::render(rsx! { Card { title: "x", count: 3 } }).await;

    assert_eq!(doc.select("section.card > h2").text(), "x");
    assert_eq!(doc.select("section.card .count").text(), "3");
    assert!(doc.select("html, head, body").is_empty(), "{doc}");
}

#[next_test::test]
async fn renders_a_raw_rsx_block() {
    let doc = next_test::render(rsx! {
        ul {
            li { Badge { label: "new" } }
            li { Divider {} }
        }
    })
    .await;

    assert_eq!(doc.select("ul > li > span.badge").text(), "new");
    assert_eq!(doc.select("ul > li > hr.divider").len(), 1);
}

#[next_test::test]
async fn displays_in_the_normalised_form_html_uses() {
    let doc = next_test::render(rsx! {
        p { class: "b a",   "  spaced\n   out  " }
    })
    .await;

    assert_eq!(doc.to_string(), "<p class=\"b a\">spaced out</p>\n");
}

#[next_test::test]
async fn a_whole_document_renders_as_one() {
    let doc = next_test::render(rsx! {
        html { lang: "en",
            head { title { "Doc" } }
            body { p { "hi" } }
        }
    })
    .await;

    assert_eq!(doc.select("html[lang='en'] > head > title").text(), "Doc");
    assert_eq!(doc.select("html > body > p").text(), "hi");
}

#[next_test::test]
async fn a_component_matches_its_snapshot() {
    let doc = next_test::render(rsx! {
        Card { title: "Todos", count: 2, subtitle: "today", tags: vec!["a".into(), "b".into()],
            Badge { label: "new" }
        }
    })
    .await;

    insta::assert_snapshot!(doc);
}

/// A component that fails.
#[component]
fn Broken() -> next::Result<impl View> {
    Err::<(), _>(next::Error::msg("the database is down"))?;
    Ok(rsx! { p { "unreachable" } })
}

#[next_test::test]
#[should_panic(expected = "the database is down")]
async fn a_view_that_fails_panics_with_its_error() {
    next_test::render(rsx! { main { Broken {} } }).await;
}
