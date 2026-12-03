//! `rsx!`: parsing into one lowered tree, then code generation from it.
//!
//! The tree in this module is the macro's one lowered representation. It is
//! validated while it's parsed, records which parts are static markup and
//! which are expressions to wrap in closures (ADR-0002), and keeps the element
//! structure. The SSR writer in [`ssr`] is generated from it; the hydrate
//! walker for islands will be generated from the same tree, which is how the
//! two stay byte-exact.

use proc_macro2::{Span, TokenStream};
use syn::ext::IdentExt;
use syn::parse::{Parse, ParseStream};
use syn::visit::Visit;
use syn::{Arm, Expr, Ident, Lit, LitStr, Pat, Path, Token, braced};

mod format;
mod ssr;
#[cfg(test)]
mod tests;

use format::Format;

/// Elements that never have children or a closing tag.
const VOID_ELEMENTS: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track",
    "wbr",
];

/// The parsed and validated body of one `rsx!` call.
pub struct Nodes(Vec<Node>);

/// One node of the lowered tree.
enum Node {
    Element(Element),
    /// A literal text node, unescaped. Static markup.
    Text(String),
    /// A format-string text node. Dynamic: wrapped in a closure.
    Format(Format),
    /// `{expr}`: any `View`. Dynamic: wrapped in a closure.
    Expr(Expr),
    /// `if cond { .. } else { .. }`, including `if let` and `else if`, which
    /// is an `else` holding one `If`.
    If {
        cond: Expr,
        then: Vec<Node>,
        els: Option<Vec<Node>>,
    },
    /// `for pat in iter { .. }`.
    For {
        pat: Pat,
        iter: Expr,
        body: Vec<Node>,
    },
    /// `match expr { pat => view, .. }`. Arm bodies are expressions that
    /// produce a `View`, usually a nested `rsx!`.
    Match {
        expr: Expr,
        arms: Vec<Arm>,
    },
    /// `Card { title: .., children.. }` or `components::Card { .. }`.
    Component(Component),
}

struct Component {
    path: Path,
    props: Vec<(PropName, Value)>,
    /// `key:`, as on an element.
    key: Option<Expr>,
    /// Passed as the `children` prop when there are any.
    children: Vec<Node>,
}

/// How a component call names a prop.
enum PropName {
    /// `title: ..`: the prop the component declares with that name.
    Ident(Ident),
    /// `"data-testid": ..`: an HTML attribute, for a component such as `Link`
    /// that passes attributes through to an element.
    Attr(LitStr),
}

struct Element {
    /// The tag as written in HTML (`r#type` is already `type`).
    tag: String,
    attrs: Vec<Attr>,
    /// `dangerous_inner_html:`, which replaces the children.
    inner_html: Option<Value>,
    /// `key:`, which ties a row of a `for` to its item. Accepted and unused on
    /// the server; the hydrate walker will use it.
    key: Option<Expr>,
    children: Vec<Node>,
}

struct Attr {
    /// The attribute as written in HTML (`aria_label` is already `aria-label`).
    name: String,
    span: Span,
    value: Value,
}

/// An attribute or prop value.
enum Value {
    /// A string literal without `{}`: static markup.
    Str(String),
    /// `true` or `false`: static markup.
    Bool(bool),
    /// A string literal with `{}`: a format string. Dynamic.
    Format(Format),
    /// Any other expression. Dynamic.
    Expr(Expr),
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
        if input.peek(Token![if]) {
            return parse_if(input);
        }
        if input.peek(Token![for]) {
            input.parse::<Token![for]>()?;
            let pat = Pat::parse_multi_with_leading_vert(input)?;
            input.parse::<Token![in]>()?;
            let iter = checked(Expr::parse_without_eager_brace(input)?)?;
            let body = parse_block(input)?;
            return Ok(Node::For { pat, iter, body });
        }
        if input.peek(Token![match]) {
            input.parse::<Token![match]>()?;
            let expr = checked(Expr::parse_without_eager_brace(input)?)?;
            let content;
            braced!(content in input);
            let mut arms = Vec::new();
            while !content.is_empty() {
                let arm: Arm = content.parse()?;
                if let Some((_, guard)) = &arm.guard {
                    check(guard)?;
                }
                check(&arm.body)?;
                arms.push(arm);
            }
            return Ok(Node::Match { expr, arms });
        }
        if input.peek(LitStr) {
            let lit: LitStr = input.parse()?;
            return Ok(if is_format(&lit) {
                Node::Format(Format::parse(&lit)?)
            } else {
                Node::Text(lit.value())
            });
        }
        if input.peek(syn::token::Brace) {
            let content;
            braced!(content in input);
            let expr = checked(content.parse()?)?;
            if !content.is_empty() {
                return Err(content.error("expected one expression inside `{ }`"));
            }
            return Ok(Node::Expr(expr));
        }
        if input.peek(Ident::peek_any) {
            let mut path = Path::from(Ident::parse_any(input)?);
            while input.peek(Token![::]) {
                path.segments.push_punct(input.parse()?);
                path.segments.push_value(Ident::parse_any(input)?.into());
            }
            let last = &path.segments.last().expect("a path has a segment").ident;
            let unraw = last.unraw().to_string();
            let is_component = unraw.starts_with(|c: char| c.is_ascii_uppercase());
            if !input.peek(syn::token::Brace) {
                return Err(input.error(format!("expected `{{` after `{unraw}`")));
            }
            let content;
            braced!(content in input);
            if is_component {
                return Ok(Node::Component(parse_component_body(path, &content)?));
            }
            if path.segments.len() > 1 {
                return Err(syn::Error::new(
                    last.span(),
                    format!("`{unraw}` isn't a component; component names are PascalCase"),
                ));
            }
            let name = last.clone();
            return Ok(Node::Element(parse_element_body(&name, &content)?));
        }
        Err(input.error("expected an element, a string literal or a `{expression}`"))
    }
}

/// `if cond { .. }`, then any `else if` / `else`.
fn parse_if(input: ParseStream) -> syn::Result<Node> {
    input.parse::<Token![if]>()?;
    let cond = checked(Expr::parse_without_eager_brace(input)?)?;
    let then = parse_block(input)?;
    let els = if input.parse::<Option<Token![else]>>()?.is_some() {
        if input.peek(Token![if]) {
            Some(vec![parse_if(input)?])
        } else {
            Some(parse_block(input)?)
        }
    } else {
        None
    };
    Ok(Node::If { cond, then, els })
}

/// `{ nodes }`.
fn parse_block(input: ParseStream) -> syn::Result<Vec<Node>> {
    let content;
    braced!(content in input);
    let Nodes(nodes) = content.parse()?;
    Ok(nodes)
}

fn is_attr_start(input: ParseStream) -> bool {
    (input.peek(Ident::peek_any) || input.peek(LitStr))
        && input.peek2(Token![:])
        && !input.peek2(Token![::])
}

fn parse_element_body(name: &Ident, input: ParseStream) -> syn::Result<Element> {
    let tag = name.unraw().to_string();
    let mut attrs = Vec::new();
    let mut inner_html = None;
    let mut key = None;
    let mut children = Vec::new();
    while !input.is_empty() {
        if is_attr_start(input) {
            if !children.is_empty() {
                return Err(input.error("attributes must come before an element's children"));
            }
            let (ident, attr_name, span) = if input.peek(LitStr) {
                let lit: LitStr = input.parse()?;
                (None, lit.value(), lit.span())
            } else {
                let ident = Ident::parse_any(input)?;
                let raw = ident.unraw().to_string();
                (Some(raw.clone()), raw.replace('_', "-"), ident.span())
            };
            input.parse::<Token![:]>()?;
            check_islands_only(&attr_name, ident.as_deref(), span)?;
            if ident.as_deref() == Some("key") {
                key = Some(checked(input.parse()?)?);
                let _ = input.parse::<Option<Token![,]>>()?;
                continue;
            }
            let value = parse_value(input)?;
            if ident.as_deref() == Some("dangerous_inner_html") {
                inner_html = Some(value);
            } else {
                attrs.push(Attr {
                    name: attr_name,
                    span,
                    value,
                });
            }
        } else {
            children.push(input.parse()?);
        }
        let _ = input.parse::<Option<Token![,]>>()?;
    }
    let is_void = VOID_ELEMENTS.contains(&tag.as_str());
    if is_void && (!children.is_empty() || inner_html.is_some()) {
        return Err(syn::Error::new(
            name.span(),
            format!("`{tag}` is a void element and can't have children"),
        ));
    }
    if inner_html.is_some() && !children.is_empty() {
        return Err(syn::Error::new(
            name.span(),
            "`dangerous_inner_html` replaces an element's children, so it can't have any",
        ));
    }
    Ok(Element {
        tag,
        attrs,
        inner_html,
        key,
        children,
    })
}

fn parse_component_body(path: Path, input: ParseStream) -> syn::Result<Component> {
    let mut props: Vec<(PropName, Value)> = Vec::new();
    let mut key = None;
    let mut children = Vec::new();
    while !input.is_empty() {
        if is_attr_start(input) {
            if !children.is_empty() {
                return Err(input.error("props must come before a component's children"));
            }
            if input.peek(LitStr) {
                let name: LitStr = input.parse()?;
                input.parse::<Token![:]>()?;
                let attr = name.value();
                check_islands_only(&attr, None, name.span())?;
                if props
                    .iter()
                    .any(|(p, _)| matches!(p, PropName::Attr(p) if p.value() == attr))
                {
                    return Err(syn::Error::new(
                        name.span(),
                        format!("the attribute `{attr}` is passed twice"),
                    ));
                }
                props.push((PropName::Attr(name), parse_value(input)?));
                let _ = input.parse::<Option<Token![,]>>()?;
                continue;
            }
            let name = Ident::parse_any(input)?;
            input.parse::<Token![:]>()?;
            if name == "key" {
                key = Some(checked(input.parse()?)?);
            } else if props
                .iter()
                .any(|(p, _)| matches!(p, PropName::Ident(p) if *p == name))
            {
                return Err(syn::Error::new(
                    name.span(),
                    format!("the prop `{name}` is passed twice"),
                ));
            } else {
                props.push((PropName::Ident(name), parse_value(input)?));
            }
        } else {
            children.push(input.parse()?);
        }
        let _ = input.parse::<Option<Token![,]>>()?;
    }
    Ok(Component {
        path,
        props,
        key,
        children,
    })
}

/// Rejects event handlers and `bind_*`, which belong to islands.
fn check_islands_only(name: &str, ident: Option<&str>, span: Span) -> syn::Result<()> {
    if name.starts_with("on") && name.len() > 2 {
        return Err(syn::Error::new(
            span,
            format!(
                "event handlers (`{name}`) belong to islands (`#[client]`), which are not supported yet"
            ),
        ));
    }
    if let Some(bind) = ident.filter(|i| i.starts_with("bind_")) {
        return Err(syn::Error::new(
            span,
            format!("`{bind}` belongs to islands (`#[client]`), which are not supported yet"),
        ));
    }
    Ok(())
}

fn parse_value(input: ParseStream) -> syn::Result<Value> {
    let expr = checked(input.parse()?)?;
    Ok(match expr {
        Expr::Lit(syn::ExprLit {
            lit: Lit::Str(lit),
            ref attrs,
        }) if attrs.is_empty() => {
            if is_format(&lit) {
                Value::Format(Format::parse(&lit)?)
            } else {
                Value::Str(lit.value())
            }
        }
        Expr::Lit(syn::ExprLit {
            lit: Lit::Bool(b),
            ref attrs,
        }) if attrs.is_empty() => Value::Bool(b.value),
        expr => Value::Expr(expr),
    })
}

/// `expr`, if it has no `.await` or `?` outside nested closures, async
/// blocks and items.
fn checked(expr: Expr) -> syn::Result<Expr> {
    check(&expr)?;
    Ok(expr)
}

/// Rejects `.await` and `?` in an expression `rsx!` wraps in a closure, where
/// they can't reach the enclosing fn (ADR-0002).
fn check(expr: &Expr) -> syn::Result<()> {
    struct Finder(Option<syn::Error>);

    impl<'ast> Visit<'ast> for Finder {
        fn visit_expr_await(&mut self, e: &'ast syn::ExprAwait) {
            self.0.get_or_insert_with(|| {
                syn::Error::new(
                    e.await_token.span,
                    "`.await` can't be used inside `rsx!`; await above it, then use the value",
                )
            });
        }

        fn visit_expr_try(&mut self, e: &'ast syn::ExprTry) {
            self.0.get_or_insert_with(|| {
                syn::Error::new(
                    e.question_token.span,
                    "`?` can't be used inside `rsx!`; use it above, then end with `Ok(rsx! { .. })`",
                )
            });
        }

        // These start a new body, where `.await` and `?` mean something else.
        fn visit_expr_closure(&mut self, _: &'ast syn::ExprClosure) {}
        fn visit_expr_async(&mut self, _: &'ast syn::ExprAsync) {}
        fn visit_item(&mut self, _: &'ast syn::Item) {}
    }

    let mut finder = Finder(None);
    finder.visit_expr(expr);
    finder.0.map_or(Ok(()), Err)
}

/// A string literal with `{` or `}` is a format string.
fn is_format(lit: &LitStr) -> bool {
    let value = lit.value();
    value.contains('{') || value.contains('}')
}

/// Expands a parsed `rsx!` body into a `View`.
pub fn expand(nodes: Nodes) -> TokenStream {
    ssr::expand(&nodes)
}
