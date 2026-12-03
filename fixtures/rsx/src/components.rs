//! Shared components for the fixture's page, one per prop kind.

use next::{AnyView, Children, View, component, rsx};

/// A card with every prop kind.
#[component]
pub fn Card(
    #[prop(into)] title: String,
    count: u32,
    #[prop(optional)] subtitle: Option<&'static str>,
    #[prop(optional)] compact: bool,
    #[prop(optional, into)] footer: Option<AnyView>,
    #[prop(default = 2)] level: u8,
    #[prop(default)] tags: Vec<String>,
    children: Children,
) -> impl View {
    rsx! {
        section { class: if compact { "card compact" } else { "card" }, data_level: level,
            h2 { "{title}" }
            if let Some(subtitle) = subtitle {
                p { class: "subtitle", {subtitle} }
            }
            p { class: "count", {count} }
            p { class: "tags", {tags.join(",")} }
            div { class: "body", {children} }
            if let Some(footer) = footer {
                footer { {footer} }
            }
        }
    }
}

/// A component without children.
#[component]
pub fn Badge(label: &'static str) -> impl View {
    rsx! { span { class: "badge", {label} } }
}

/// A component without props.
#[component]
pub fn Divider() -> impl View {
    rsx! { hr { class: "divider" } }
}
