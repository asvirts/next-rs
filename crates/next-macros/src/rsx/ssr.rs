//! The SSR writer: generates code that writes the lowered tree as HTML.
//!
//! Static markup is escaped at expansion time and coalesced into one
//! `Html::raw` call per run. Every dynamic part goes through a helper in
//! `next::view::__rsx` that takes it as an `FnOnce` closure (ADR-0002); on the
//! server each closure runs once, in document order.

use proc_macro2::TokenStream;
use quote::{quote, quote_spanned};
use syn::spanned::Spanned;
use syn::{BinOp, Expr, Ident};

use super::{Component, Element, Node, Nodes, PropName, VOID_ELEMENTS, Value};

pub fn expand(Nodes(nodes): &Nodes) -> TokenStream {
    let body = Writer::block(nodes);
    quote! {
        ::next::view::ViewFn(move |__out: &mut ::next::view::Html| {
            #body
        })
    }
}

/// Collects statements, merging adjacent static markup into one string.
#[derive(Default)]
struct Writer {
    stmts: Vec<TokenStream>,
    pending: String,
}

impl Writer {
    /// The statements that write `nodes`.
    fn block(nodes: &[Node]) -> TokenStream {
        let mut w = Writer::default();
        for node in nodes {
            w.node(node);
        }
        w.flush();
        let stmts = w.stmts;
        quote!(#(#stmts)*)
    }

    fn raw(&mut self, s: &str) {
        self.pending.push_str(s);
    }

    fn flush(&mut self) {
        if !self.pending.is_empty() {
            let s = std::mem::take(&mut self.pending);
            self.stmts.push(quote!(__out.raw(#s);));
        }
    }

    fn stmt(&mut self, stmt: TokenStream) {
        self.flush();
        self.stmts.push(stmt);
    }

    fn node(&mut self, node: &Node) {
        match node {
            Node::Text(text) => {
                let mut escaped = String::new();
                escape(text, false, &mut escaped);
                self.raw(&escaped);
            }
            Node::Format(format) => {
                let span = format.span();
                let string = format.to_string_expr();
                self.stmt(quote_spanned!(span=>
                    ::next::view::__rsx::text(__out, || #string);
                ));
            }
            Node::Expr(expr) => {
                let span = expr.span();
                self.stmt(quote_spanned!(span=>
                    ::next::view::__rsx::view(__out, || #expr);
                ));
            }
            Node::Element(el) => self.element(el),
            Node::Component(c) => self.component(c),
            Node::If { cond, then, els } => {
                let cond = wrap_cond(cond);
                let then = Writer::block(then);
                let els = els.as_ref().map(|els| {
                    let els = Writer::block(els);
                    quote!(else { #els })
                });
                self.stmt(quote!(if #cond { #then } #els));
            }
            Node::For { pat, iter, body } => {
                let iter = eval(iter);
                let body = Writer::block(body);
                self.stmt(quote!(for #pat in #iter { #body }));
            }
            Node::Match { expr, arms } => {
                let expr = eval(expr);
                let arms = arms.iter().map(|arm| {
                    let pat = &arm.pat;
                    let guard = arm.guard.as_ref().map(|(_, guard)| {
                        let guard = eval(guard);
                        quote!(if #guard)
                    });
                    let body = &arm.body;
                    let span = body.span();
                    quote_spanned!(span=> #pat #guard => ::next::view::__rsx::view(__out, || #body),)
                });
                self.stmt(quote!(match #expr { #(#arms)* }));
            }
        }
    }

    fn component(&mut self, c: &Component) {
        let path = &c.path;
        let span = path.span();
        if let Some(key) = &c.key {
            self.key(key);
        }
        let mut builder = quote_spanned!(span=> ::next::view::__rsx::props(&#path));
        for (name, value) in &c.props {
            let value = match value {
                Value::Str(s) => quote!(#s),
                Value::Bool(b) => quote!(#b),
                Value::Format(format) => format.to_string_expr(),
                Value::Expr(expr) => quote!(#expr),
            };
            builder = match name {
                PropName::Ident(name) => quote!(#builder.#name(|| #value)),
                PropName::Attr(name) => {
                    let span = name.span();
                    quote_spanned!(span=>
                        ::next::view::__rsx::Attributes::attr(#builder, #name, || #value)
                    )
                }
            };
        }
        let children = (!c.children.is_empty()).then(|| {
            let body = Writer::block(&c.children);
            let children = Ident::new("children", span);
            quote_spanned!(span=>
                .#children(|| ::next::view::AnyView::new(
                    ::next::view::ViewFn(move |__out: &mut ::next::view::Html| { #body })
                ))
            )
        });
        let build = quote_spanned!(span=> build);
        self.stmt(quote_spanned!(span=>
            ::next::view::__rsx::view(__out, || (#path)(
                #builder #children .#build()
            ));
        ));
    }

    fn key(&mut self, key: &Expr) {
        // The server never reads a key, but its expression still counts as a
        // use of the values it names.
        let span = key.span();
        self.stmt(quote_spanned!(span=> let _ = || { let _ = &(#key); };));
    }

    fn element(&mut self, el: &Element) {
        let tag = &el.tag;
        if let Some(key) = &el.key {
            self.key(key);
        }
        self.raw(&format!("<{tag}"));
        for attr in &el.attrs {
            let name = &attr.name;
            match &attr.value {
                Value::Str(s) => {
                    let mut escaped = String::new();
                    escape(s, true, &mut escaped);
                    self.raw(&format!(" {name}=\"{escaped}\""));
                }
                Value::Bool(true) => self.raw(&format!(" {name}")),
                Value::Bool(false) => {}
                Value::Format(format) => {
                    let span = attr.span;
                    let string = format.to_string_expr();
                    self.stmt(quote_spanned!(span=>
                        ::next::view::__rsx::attr(__out, #name, || #string);
                    ));
                }
                Value::Expr(expr) => {
                    let span = attr.span;
                    self.stmt(quote_spanned!(span=>
                        ::next::view::__rsx::attr(__out, #name, || #expr);
                    ));
                }
            }
        }
        self.raw(">");
        if let Some(html) = &el.inner_html {
            match html {
                Value::Str(s) => self.raw(s),
                Value::Bool(b) => self.raw(&b.to_string()),
                Value::Format(format) => {
                    let span = format.span();
                    let string = format.to_string_expr();
                    self.stmt(quote_spanned!(span=>
                        ::next::view::__rsx::inner_html(__out, || #string);
                    ));
                }
                Value::Expr(expr) => {
                    let span = expr.span();
                    self.stmt(quote_spanned!(span=>
                        ::next::view::__rsx::inner_html(__out, || #expr);
                    ));
                }
            }
        }
        for child in &el.children {
            self.node(child);
        }
        if !VOID_ELEMENTS.contains(&tag.as_str()) {
            self.raw(&format!("</{tag}>"));
        }
    }
}

/// An expression wrapped in a closure that runs once, here.
fn eval(expr: &Expr) -> TokenStream {
    let span = expr.span();
    quote_spanned!(span=> ::next::view::__rsx::eval(|| #expr))
}

/// Wraps an `if` condition's operands, keeping `let` patterns and `&&`
/// chains in place so `if let` and let chains still bind.
fn wrap_cond(cond: &Expr) -> TokenStream {
    match cond {
        Expr::Let(l) => {
            let pat = &l.pat;
            let expr = eval(&l.expr);
            quote!(let #pat = #expr)
        }
        Expr::Binary(b) if matches!(b.op, BinOp::And(_)) => {
            let left = wrap_cond(&b.left);
            let right = wrap_cond(&b.right);
            quote!(#left && #right)
        }
        expr => eval(expr),
    }
}

/// Escapes static text the way `Html::text` and `Html::attr_text` do at
/// runtime, so static and dynamic output match.
fn escape(s: &str, attr: bool, out: &mut String) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attr => out.push_str("&quot;"),
            '\'' if attr => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
}
