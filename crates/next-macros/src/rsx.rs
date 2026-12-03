//! Parsing and expansion of `rsx!`.

use proc_macro2::{Span, TokenStream};
use quote::{quote, quote_spanned};
use syn::ext::IdentExt;
use syn::parse::{Parse, ParseStream};
use syn::spanned::Spanned;
use syn::{Expr, Ident, LitStr, Token, braced};

/// Elements that never have children or a closing tag.
const VOID_ELEMENTS: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track",
    "wbr",
];

pub struct Nodes(Vec<Node>);

enum Node {
    Element(Element),
    Text(LitStr),
    Expr(Expr),
}

struct Element {
    name: Ident,
    attrs: Vec<Attr>,
    children: Vec<Node>,
}

struct Attr {
    name: String,
    span: Span,
    value: Expr,
}

impl Parse for Nodes {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let mut nodes = Vec::new();
        while !input.is_empty() {
            nodes.push(input.parse()?);
            let _ = input.parse::<Option<Token![,]>>()?;
        }
        Ok(Nodes(nodes))
    }
}

impl Parse for Node {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        if input.peek(LitStr) {
            return Ok(Node::Text(input.parse()?));
        }
        if input.peek(syn::token::Brace) {
            let content;
            braced!(content in input);
            let expr: Expr = content.parse()?;
            if !content.is_empty() {
                return Err(content.error("expected one expression inside `{ }`"));
            }
            return Ok(Node::Expr(expr));
        }
        if input.peek(Ident::peek_any) {
            let name = Ident::parse_any(input)?;
            let unraw = name.unraw().to_string();
            if unraw.starts_with(|c: char| c.is_ascii_uppercase()) {
                return Err(syn::Error::new(
                    name.span(),
                    format!(
                        "`{unraw}` looks like a component; components (`#[component]`) are not supported yet"
                    ),
                ));
            }
            if !input.peek(syn::token::Brace) {
                return Err(input.error(format!("expected `{{` after element `{unraw}`")));
            }
            let content;
            braced!(content in input);
            return Ok(Node::Element(parse_element_body(name, &content)?));
        }
        Err(input.error("expected an element, a string literal or a `{expression}`"))
    }
}

fn is_attr_start(input: ParseStream) -> bool {
    (input.peek(Ident::peek_any) || input.peek(LitStr))
        && input.peek2(Token![:])
        && !input.peek2(Token![::])
}

fn parse_element_body(name: Ident, input: ParseStream) -> syn::Result<Element> {
    let mut attrs = Vec::new();
    let mut children = Vec::new();
    while !input.is_empty() {
        if is_attr_start(input) {
            if !children.is_empty() {
                return Err(input.error("attributes must come before an element's children"));
            }
            let (attr_name, span) = if input.peek(LitStr) {
                let lit: LitStr = input.parse()?;
                (lit.value(), lit.span())
            } else {
                let ident = Ident::parse_any(input)?;
                (ident.unraw().to_string().replace('_', "-"), ident.span())
            };
            input.parse::<Token![:]>()?;
            if attr_name.starts_with("on") && attr_name.len() > 2 {
                return Err(syn::Error::new(
                    span,
                    "event handlers belong to islands (`#[client]`), which are not supported yet",
                ));
            }
            let value: Expr = input.parse()?;
            attrs.push(Attr {
                name: attr_name,
                span,
                value,
            });
        } else {
            children.push(input.parse()?);
        }
        let _ = input.parse::<Option<Token![,]>>()?;
    }
    let tag = name.unraw().to_string();
    if VOID_ELEMENTS.contains(&tag.as_str()) && !children.is_empty() {
        return Err(syn::Error::new(
            name.span(),
            format!("`{tag}` is a void element and can't have children"),
        ));
    }
    Ok(Element {
        name,
        attrs,
        children,
    })
}

/// Static markup is collected into string literals so adjacent tags are one
/// `raw` call.
struct Writer {
    stmts: Vec<TokenStream>,
    pending: String,
}

impl Writer {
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
            Node::Text(lit) => {
                let value = lit.value();
                if value.contains('{') || value.contains('}') {
                    let span = lit.span();
                    self.stmt(quote_spanned!(span=> __out.text(&::std::format!(#lit));));
                } else {
                    let mut escaped = ::std::string::String::new();
                    escape_text(&value, &mut escaped);
                    self.raw(&escaped);
                }
            }
            Node::Expr(expr) => {
                let span = expr.span();
                self.stmt(quote_spanned!(span=> ::next::view::View::render(#expr, __out);));
            }
            Node::Element(el) => {
                let tag = el.name.unraw().to_string();
                self.raw(&format!("<{tag}"));
                for attr in &el.attrs {
                    let name = &attr.name;
                    let value = &attr.value;
                    let span = attr.span;
                    self.stmt(quote_spanned!(span=> ::next::view::AttrValue::write_attr(#value, #name, __out);));
                }
                self.raw(">");
                for child in &el.children {
                    self.node(child);
                }
                if !VOID_ELEMENTS.contains(&tag.as_str()) {
                    self.raw(&format!("</{tag}>"));
                }
            }
        }
    }
}

fn escape_text(s: &str, out: &mut String) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c => out.push(c),
        }
    }
}

pub fn expand(Nodes(nodes): Nodes) -> TokenStream {
    let mut w = Writer {
        stmts: Vec::new(),
        pending: String::new(),
    };
    for node in &nodes {
        w.node(node);
    }
    w.flush();
    let stmts = w.stmts;
    quote! {
        ::next::view::ViewFn(move |__out: &mut ::next::view::Html| {
            #(#stmts)*
        })
    }
}
