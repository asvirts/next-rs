//! Compile errors `rsx!` reports while parsing.

use super::Nodes;

fn error(src: &str) -> String {
    match syn::parse_str::<Nodes>(src) {
        Ok(_) => panic!("`{src}` parsed"),
        Err(e) => e.to_string(),
    }
}

#[test]
fn await_and_try_belong_above_the_macro() {
    assert!(error("p { {load().await} }").contains("`.await` can't be used inside `rsx!`"));
    assert!(error("p { title: name()?, }").contains("`?` can't be used inside `rsx!`"));
    assert!(error(r#"p { "{user()?.name}" }"#).contains("`?` can't be used"));
    assert!(error("if ok()? { p {} }").contains("`?` can't be used"));
    // Inside a closure or async block, they mean something else.
    assert!(
        syn::parse_str::<Nodes>(
            "p { {list.iter().map(|x| x.parse::<u8>()).sum::<Result<u8, _>>().ok()} }"
        )
        .is_ok()
    );
    assert!(syn::parse_str::<Nodes>("p { {async { f().await }} }").is_ok());
}

#[test]
fn islands_only_syntax_is_not_supported_yet() {
    assert!(error("button { onclick: move |_| {} }").contains("not supported yet"));
    assert!(error("input { bind_checked: on }").contains("not supported yet"));
    assert!(error(r#"Link { "onclick": f }"#).contains("not supported yet"));
}

#[test]
fn components_take_attributes_named_by_a_string_once() {
    assert!(syn::parse_str::<Nodes>(r#"Link { href: r, "data-id": 1, "data-x": "y" }"#).is_ok());
    assert!(error(r#"Link { "data-id": 1, "data-id": 2 }"#).contains("`data-id` is passed twice"));
}

#[test]
fn bad_format_strings_and_void_children_are_errors() {
    assert!(error(r#"p { "{}" }"#).contains("needs an expression inside"));
    assert!(error(r#"p { "a } b" }"#).contains("unmatched `}`"));
    assert!(error(r#"p { "a { b" }"#).contains("unmatched `{`"));
    assert!(error(r#"br { "x" }"#).contains("void element"));
    assert!(
        error(r#"div { dangerous_inner_html: x, "y" }"#).contains("replaces an element's children")
    );
    assert!(error("Card { a: 1, a: 2 }").contains("passed twice"));
}

#[test]
fn format_strings_keep_paths_and_specs_apart() {
    assert!(syn::parse_str::<Nodes>(r#"p { "{std::f64::consts::PI:.2} {a::b} {x:>8}" }"#).is_ok());
}
