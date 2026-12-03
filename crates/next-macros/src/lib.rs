//! Procedural macros for next.rs. Use them through the `next` and `next-test`
//! crates, which re-export them.

#![warn(missing_docs)]

use proc_macro::TokenStream;
use quote::quote;
use syn::parse_macro_input;

mod rsx;
mod test;

/// Writes markup in Dioxus-style syntax and returns a `View`.
///
/// ```ignore
/// rsx! {
///     main { class: "page",
///         h1 { "Hello, {name}" }
///         {children}
///     }
/// }
/// ```
///
/// Elements are a lowercase name and a brace block. Inside the block,
/// attributes (`name: value,`) come first, then children: string literals
/// (format strings, so `"{name}"` interpolates), `{expr}` for any `View`, and
/// nested elements. Text and attribute values are escaped.
#[proc_macro]
pub fn rsx(input: TokenStream) -> TokenStream {
    let nodes = parse_macro_input!(input as rsx::Nodes);
    rsx::expand(nodes).into()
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
