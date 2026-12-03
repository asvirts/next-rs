use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::ItemFn;

/// The path to the app crate a test is compiled for: `crate` inside the app's
/// own unit tests, otherwise the app's library crate.
pub fn app_crate_path() -> TokenStream {
    let pkg = std::env::var("CARGO_PKG_NAME")
        .unwrap_or_default()
        .replace('-', "_");
    let compiling = std::env::var("CARGO_CRATE_NAME").unwrap_or_default();
    // Cargo sets CARGO_TARGET_TMPDIR only for integration tests and benches.
    let integration = std::env::var_os("CARGO_TARGET_TMPDIR").is_some();
    if compiling == pkg && !integration {
        quote!(crate)
    } else {
        let ident = format_ident!("{}", pkg);
        quote!(::#ident)
    }
}

pub fn expand(attr: TokenStream, mut func: ItemFn) -> TokenStream {
    if !attr.is_empty() {
        return syn::Error::new_spanned(attr, "`#[next_test::test]` takes no arguments")
            .to_compile_error();
    }
    if func.sig.asyncness.take().is_none() {
        return syn::Error::new_spanned(
            func.sig.fn_token,
            "`#[next_test::test]` goes on an `async fn`",
        )
        .to_compile_error();
    }
    let attrs = &func.attrs;
    let vis = &func.vis;
    let sig = &func.sig;
    let body = &func.block;
    quote! {
        #[::core::prelude::v1::test]
        #(#attrs)*
        #vis #sig {
            ::next_test::__private::run(async move #body)
        }
    }
}
