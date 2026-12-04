//! `#[component]`: props as fn args, turned into a props struct and a builder
//! that `rsx!` fills.
//!
//! ```ignore
//! #[component]
//! pub fn Card(#[prop(into)] title: String, children: Children) -> impl View { .. }
//! ```
//!
//! becomes `pub fn Card(props: CardProps) -> impl View`, a `CardProps` struct,
//! and a `CardPropsBuilder` whose type records which props are set. A call
//! that misses a required prop fails at `build()`, and the error names the
//! prop through its slot's type, `Missing<prop_name>`. Every
//! setter takes the closure `rsx!` wraps the prop expression in; plain setters
//! convert it through `IntoProp`, whose marker parameter leaves room for
//! `Signal<T>` props (ADR-0002).
//!
//! An `async fn` component is a Server component. Its body moves into an
//! inner `async fn` with the same signature, and the component returns that
//! future as an `AsyncView`, which runs alongside the rest of the page.

use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote, quote_spanned};
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::{
    Expr, FnArg, GenericArgument, GenericParam, Ident, ItemFn, Meta, Pat, PathArguments, Token,
    Type,
};

pub fn expand(attr: TokenStream, func: ItemFn) -> syn::Result<TokenStream> {
    if !attr.is_empty() {
        return Err(syn::Error::new(
            attr.span(),
            "`#[component]` takes no arguments",
        ));
    }
    let sig = &func.sig;
    let name = &sig.ident;
    if !name
        .to_string()
        .starts_with(|c: char| c.is_ascii_uppercase())
    {
        return Err(syn::Error::new(
            name.span(),
            "component names are PascalCase, so `rsx!` can tell `Card {}` from `div {}`",
        ));
    }
    let props = sig
        .inputs
        .iter()
        .map(Prop::parse)
        .collect::<syn::Result<Vec<_>>>()?;

    let vis = &func.vis;
    let attrs = &func.attrs;
    let stmts = &func.block.stmts;
    let output = &sig.output;
    let props_ty = format_ident!("{name}Props");
    let builder_ty = format_ident!("{name}PropsBuilder");
    let names_mod = format_ident!("__{name}Props");
    let (impl_generics, ty_generics, where_clause) = sig.generics.split_for_impl();
    let generic_params: Vec<&GenericParam> = sig.generics.params.iter().collect();
    let generic_args = generic_args(&sig.generics.params);

    let fields: Vec<&Ident> = props.iter().map(|p| &p.name).collect();
    let pats = props.iter().map(|p| &p.pat);
    let tys: Vec<&Type> = props.iter().map(|p| &p.ty).collect();
    let slots: Vec<Ident> = (0..props.len()).map(|i| format_ident!("__P{i}")).collect();
    let missing = fields
        .iter()
        .map(|f| quote!(::next::view::__rsx::Missing<#names_mod::#f>));

    let setters = props.iter().enumerate().map(|(i, prop)| {
        let field = &prop.name;
        let out_slots = slots.iter().enumerate().map(|(j, slot)| {
            if i == j {
                let ty = &prop.ty;
                quote!(::next::view::__rsx::Set<#ty>)
            } else {
                quote!(#slot)
            }
        });
        let (target, wrap) = match (&prop.kind, option_inner(&prop.ty)) {
            (Kind::Optional, Some(inner)) => (inner, quote!(::core::option::Option::Some)),
            _ => (&prop.ty, quote!()),
        };
        let (generics, param, value) = if prop.into {
            (
                quote!(<__U: ::core::convert::Into<#target>>),
                quote!(impl ::core::ops::FnOnce() -> __U),
                quote!(::core::convert::Into::into(value())),
            )
        } else {
            (
                quote!(<__M>),
                quote!(impl ::next::view::__rsx::IntoProp<#target, __M>),
                quote!(::next::view::__rsx::IntoProp::into_prop(value)),
            )
        };
        let others: Vec<_> = fields.iter().filter(|f| **f != field).collect();
        quote! {
            pub fn #field #generics(self, value: #param) -> #builder_ty<#generic_args #(#out_slots,)*> {
                let #builder_ty { #(#others,)* __props, .. } = self;
                #builder_ty {
                    #field: ::next::view::__rsx::Set(#wrap(#value)),
                    #(#others,)*
                    __props,
                }
            }
        }
    });
    let bounds = props.iter().zip(&slots).map(|(prop, slot)| {
        let ty = &prop.ty;
        match prop.kind {
            Kind::Required => quote!(#slot: ::next::view::__rsx::Required<#ty>),
            _ => quote!(#slot: ::next::view::__rsx::OrDefault<#ty>),
        }
    });
    let values = props.iter().map(|prop| {
        let field = &prop.name;
        let span = prop.span;
        match &prop.kind {
            Kind::Required => {
                quote_spanned!(span=> ::next::view::__rsx::Required::take(self.#field))
            }
            Kind::Optional | Kind::Default(None) => quote_spanned!(span=>
                ::next::view::__rsx::OrDefault::or_else(self.#field, ::core::default::Default::default)
            ),
            Kind::Default(Some(expr)) => quote_spanned!(span=>
                ::next::view::__rsx::OrDefault::or_else(self.#field, || #expr)
            ),
        }
    });

    let doc_props = format!("The props of [`{name}`], which `rsx!` builds.");
    let component = if sig.asyncness.is_some() {
        let inner = format_ident!("__{name}");
        let generics = &sig.generics;
        quote! {
            #(#attrs)*
            #[allow(non_snake_case)]
            #vis fn #name #impl_generics(__props: #props_ty #ty_generics) -> impl ::next::View #where_clause {
                #[allow(non_snake_case)]
                async fn #inner #generics(#(#pats: #tys,)*) #output #where_clause {
                    #(#stmts)*
                }
                let #props_ty { #(#fields,)* } = __props;
                ::next::view::AsyncView::new(#inner(#(#fields,)*))
            }
        }
    } else {
        quote! {
            #(#attrs)*
            #[allow(non_snake_case)]
            #vis fn #name #impl_generics(__props: #props_ty #ty_generics) #output #where_clause {
                let #props_ty { #(#pats,)* } = __props;
                #(#stmts)*
            }
        }
    };
    Ok(quote! {
        #component

        #[doc = #doc_props]
        #[doc(hidden)]
        #[allow(missing_docs)]
        #vis struct #props_ty #impl_generics #where_clause {
            #(#fields: #tys,)*
        }

        /// Names for the props of a component, so a missing prop's error
        /// names it.
        #[doc(hidden)]
        #[allow(non_camel_case_types, non_snake_case, missing_docs)]
        #vis mod #names_mod {
            #(pub struct #fields;)*
        }

        #[doc(hidden)]
        #[allow(non_camel_case_types, missing_docs)]
        #vis struct #builder_ty<#(#generic_params,)* #(#slots,)*> #where_clause {
            #(#fields: #slots,)*
            __props: ::core::marker::PhantomData<fn() -> #props_ty #ty_generics>,
        }

        impl #impl_generics ::next::view::__rsx::Props for #props_ty #ty_generics #where_clause {
            type Builder = #builder_ty<#generic_args #(#missing,)*>;

            fn builder() -> Self::Builder {
                #builder_ty {
                    #(#fields: ::next::view::__rsx::Missing::new(),)*
                    __props: ::core::marker::PhantomData,
                }
            }
        }

        #[allow(non_camel_case_types, missing_docs)]
        impl<#(#generic_params,)* #(#slots,)*> #builder_ty<#generic_args #(#slots,)*> #where_clause {
            #(#setters)*
        }

        #[allow(non_camel_case_types, missing_docs)]
        impl<#(#generic_params,)* #(#bounds,)*> #builder_ty<#generic_args #(#slots,)*> #where_clause {
            pub fn build(self) -> #props_ty #ty_generics {
                #props_ty { #(#fields: #values,)* }
            }
        }
    })
}

/// One fn arg.
struct Prop {
    name: Ident,
    pat: Pat,
    ty: Type,
    kind: Kind,
    into: bool,
    span: Span,
}

enum Kind {
    Required,
    /// `#[prop(optional)]`: `Default::default()` when omitted, and an
    /// `Option<T>` prop is passed as a `T`.
    Optional,
    /// `#[prop(default)]` or `#[prop(default = expr)]`.
    Default(Option<Box<Expr>>),
}

impl Prop {
    fn parse(arg: &FnArg) -> syn::Result<Self> {
        let FnArg::Typed(arg) = arg else {
            return Err(syn::Error::new(arg.span(), "a component can't take `self`"));
        };
        let name = match &*arg.pat {
            Pat::Ident(ident) => ident.ident.clone(),
            pat => {
                return Err(syn::Error::new(
                    pat.span(),
                    "a prop needs a plain name, which callers write as `name: value`",
                ));
            }
        };
        if let Type::ImplTrait(ty) = &*arg.ty {
            return Err(syn::Error::new(
                ty.span(),
                "a prop can't be `impl Trait`; use a generic parameter instead",
            ));
        }
        let mut kind = Kind::Required;
        let mut into = false;
        // `children` defaults to empty, for calls that pass no child nodes.
        if name == "children" {
            kind = Kind::Default(None);
        }
        for attr in &arg.attrs {
            if !attr.path().is_ident("prop") {
                return Err(syn::Error::new(
                    attr.span(),
                    "only `#[prop(..)]` is allowed on a component's props",
                ));
            }
            let metas = attr.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)?;
            for meta in metas {
                match &meta {
                    Meta::Path(p) if p.is_ident("into") => into = true,
                    Meta::Path(p) if p.is_ident("optional") => kind = Kind::Optional,
                    Meta::Path(p) if p.is_ident("default") => kind = Kind::Default(None),
                    Meta::NameValue(nv) if nv.path.is_ident("default") => {
                        kind = Kind::Default(Some(Box::new(nv.value.clone())));
                    }
                    _ => {
                        return Err(syn::Error::new(
                            meta.span(),
                            "expected `into`, `optional`, `default` or `default = value`",
                        ));
                    }
                }
            }
        }
        let mut pat = (*arg.pat).clone();
        if let Pat::Ident(ident) = &mut pat {
            ident.attrs.clear();
        }
        Ok(Prop {
            span: name.span(),
            name,
            pat,
            ty: (*arg.ty).clone(),
            kind,
            into,
        })
    }
}

/// `T` if `ty` is `Option<T>`.
fn option_inner(ty: &Type) -> Option<&Type> {
    let Type::Path(path) = ty else { return None };
    let last = path.path.segments.last()?;
    if last.ident != "Option" {
        return None;
    }
    let PathArguments::AngleBracketed(args) = &last.arguments else {
        return None;
    };
    match args.args.first()? {
        GenericArgument::Type(inner) if args.args.len() == 1 => Some(inner),
        _ => None,
    }
}

/// The fn's generic parameters as arguments (`'a, T, N,`), each followed by a
/// comma so slot arguments can follow.
fn generic_args(params: &Punctuated<GenericParam, Token![,]>) -> TokenStream {
    let args = params.iter().map(|p| match p {
        GenericParam::Lifetime(l) => {
            let l = &l.lifetime;
            quote!(#l)
        }
        GenericParam::Type(t) => {
            let t = &t.ident;
            quote!(#t)
        }
        GenericParam::Const(c) => {
            let c = &c.ident;
            quote!(#c)
        }
    });
    quote!(#(#args,)*)
}
