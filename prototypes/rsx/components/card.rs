//! PROTOTYPE, throwaway: "How RSX reads in practice" (asvirts/next-rs#9).
//!
//! A Shared component: props and children, not async and nothing server-only, so it
//! renders inside server components *and* inside islands. That's inferred; no extra attribute.

use next::prelude::*;

#[component]
pub fn Card(
    // `impl Into<String>` lets callers pass `"Todos"` without `.to_string()`.
    #[prop(into)] title: String,
    // Optional prop: omit it at the call site and it's `None`.
    #[prop(optional)] footer: Option<View>,
    children: Children,
) -> impl View {
    rsx! {
        section { class: "rounded-lg border p-4 shadow-sm",
            h2 { class: "mb-3 font-semibold", "{title}" }
            {children}
            if let Some(footer) = footer {
                div { class: "mt-3 border-t pt-3 text-sm", {footer} }
            }
        }
    }
}
