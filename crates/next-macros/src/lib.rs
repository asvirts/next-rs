//! Procedural macros for next.rs. Use them through the `next` and `next-test`
//! crates, which re-export them.

#![warn(missing_docs)]

use proc_macro::TokenStream;
use quote::quote;
use syn::parse_macro_input;

mod component;
mod rsx;
mod test;

/// Writes markup in Dioxus-style syntax and returns a `View`.
///
/// ```ignore
/// rsx! {
///     main { class: "page",
///         h1 { "Hello, {user.name}" }
///         input { r#type: "checkbox", checked: true }
///         div { dangerous_inner_html: post.html }
///         if posts.is_empty() {
///             p { "Nothing here yet." }
///         } else {
///             ul { for post in posts { li { key: post.id, "{post.title}" } } }
///         }
///         match remaining {
///             0 => rsx! { "All done" },
///             n => rsx! { "{n} left" },
///         }
///         Card { title: "Todos", {children} }
///     }
/// }
/// ```
///
/// Elements are a lowercase name and a brace block. Inside the block,
/// attributes (`name: value,`) come first, then children: string literals,
/// `{expr}` for any `View`, elements, components and inline `if`, `if let`,
/// `match` and `for`. A string literal with `{..}` is a format string whose
/// braces hold any expression, with an optional format spec (`{price:.2}`).
/// Text and attribute values are escaped; `dangerous_inner_html:` writes
/// trusted markup as is. `key:` ties a `for` row to its item and isn't written.
/// A PascalCase name (or a path ending in one) calls a `#[component]`.
///
/// Every non-literal expression is wrapped in a closure (ADR-0002), so
/// `.await` and `?` go above the macro. Event handlers (`on*`) and `bind_*`
/// belong to islands and are not supported yet.
#[proc_macro]
pub fn rsx(input: TokenStream) -> TokenStream {
    let nodes = parse_macro_input!(input as rsx::Nodes);
    rsx::expand(nodes).into()
}

/// Declares a component: a PascalCase fn whose args are its props, called
/// from `rsx!` as `Name { prop: value, children.. }`.
///
/// ```ignore
/// #[component]
/// pub fn Card(
///     #[prop(into)] title: String,                // takes anything `Into<String>`
///     #[prop(optional)] subtitle: Option<String>, // omittable; passed as a `String`
///     #[prop(default = 2)] level: u8,             // omittable; `2` when omitted
///     children: Children,                         // the call's child nodes
/// ) -> impl View {
///     rsx! { section { h2 { "{title}" } {children} } }
/// }
/// ```
///
/// A prop is required unless it has `#[prop(optional)]` (the type's default
/// when omitted; an `Option<T>` prop is then passed as a `T`) or
/// `#[prop(default)]` / `#[prop(default = value)]`. `#[prop(into)]` accepts
/// any value that converts into the prop's type. `children` may be omitted
/// and is then empty. A sync component is a Shared component.
///
/// An `async fn` component is a Server component. It can `.await` data above
/// its `rsx!`, and runs concurrently with the page's layouts, the page and
/// every other async component in the request. Its props must be `'static`
/// and its future `Send`.
///
/// ```ignore
/// #[component]
/// pub async fn Post(id: u32) -> impl View {
///     let post = load_post(id).await;
///     rsx! { article { h2 { "{post.title}" } } }
/// }
/// ```
#[proc_macro_attribute]
pub fn component(attr: TokenStream, item: TokenStream) -> TokenStream {
    let func = parse_macro_input!(item as syn::ItemFn);
    component::expand(attr.into(), func)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Expands to this crate's app running on a Test Platform, as a
/// `next_test::TestApp`. Re-exported as `next_test::app!`.
///
/// With no argument the Platform is a fresh Test Platform. With one, a
/// `next_test::TestAppBuilder`, the app runs on the Platform it describes.
#[proc_macro]
pub fn test_app(input: TokenStream) -> TokenStream {
    let app_crate = test::app_crate_path();
    let builder = if input.is_empty() {
        quote!(::next_test::TestApp::builder())
    } else {
        let builder = parse_macro_input!(input as syn::Expr);
        quote!(#builder)
    };
    quote!(::next_test::__private::app(
        #builder,
        #app_crate::__next_app(),
        ::core::env!("CARGO_MANIFEST_DIR"),
    ))
    .into()
}

/// Runs an `async fn` test on a current-thread runtime with a fresh Test
/// Platform installed. Re-exported as `#[next_test::test]`.
#[proc_macro_attribute]
pub fn test(attr: TokenStream, item: TokenStream) -> TokenStream {
    let func = parse_macro_input!(item as syn::ItemFn);
    test::expand(attr.into(), func).into()
}
