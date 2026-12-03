//! Format strings in `rsx!`: `"{post.title} by {author.name()}"`.
//!
//! Like Dioxus, and unlike `format!`, each `{..}` holds any Rust expression,
//! optionally followed by a format spec (`{price:.2}`, `{tags:?}`). `{{` and
//! `}}` are literal braces.

use proc_macro2::{Span, TokenStream};
use quote::{quote, quote_spanned};
use syn::{Expr, LitStr};

/// A parsed format string.
pub struct Format {
    span: Span,
    pieces: Vec<Piece>,
}

enum Piece {
    Lit(String),
    Arg { expr: Box<Expr>, spec: String },
}

impl Format {
    pub fn parse(lit: &LitStr) -> syn::Result<Self> {
        let span = lit.span();
        let value = lit.value();
        let mut pieces = Vec::new();
        let mut text = String::new();
        let mut chars = value.char_indices().peekable();
        while let Some((i, c)) = chars.next() {
            match c {
                '{' if chars.peek().is_some_and(|&(_, c)| c == '{') => {
                    chars.next();
                    text.push('{');
                }
                '}' if chars.peek().is_some_and(|&(_, c)| c == '}') => {
                    chars.next();
                    text.push('}');
                }
                '}' => {
                    return Err(syn::Error::new(
                        span,
                        "unmatched `}` in this format string; write `}}` for a literal brace",
                    ));
                }
                '{' => {
                    let start = i + 1;
                    let mut depth = 1;
                    let mut end = None;
                    for (j, c) in chars.by_ref() {
                        match c {
                            '{' => depth += 1,
                            '}' => {
                                depth -= 1;
                                if depth == 0 {
                                    end = Some(j);
                                    break;
                                }
                            }
                            _ => {}
                        }
                    }
                    let Some(end) = end else {
                        return Err(syn::Error::new(
                            span,
                            "unmatched `{` in this format string; write `{{` for a literal brace",
                        ));
                    };
                    if !text.is_empty() {
                        pieces.push(Piece::Lit(std::mem::take(&mut text)));
                    }
                    pieces.push(parse_arg(&value[start..end], span)?);
                }
                c => text.push(c),
            }
        }
        if !text.is_empty() {
            pieces.push(Piece::Lit(text));
        }
        Ok(Format { span, pieces })
    }

    /// An expression that builds the `String`.
    pub fn to_string_expr(&self) -> TokenStream {
        let mut template = String::new();
        let mut args = Vec::new();
        for piece in &self.pieces {
            match piece {
                Piece::Lit(s) => template.push_str(&s.replace('{', "{{").replace('}', "}}")),
                Piece::Arg { expr, spec } => {
                    template.push('{');
                    if !spec.is_empty() {
                        template.push(':');
                        template.push_str(spec);
                    }
                    template.push('}');
                    args.push(quote!((#expr)));
                }
            }
        }
        let template = LitStr::new(&template, self.span);
        quote_spanned!(self.span=> ::std::format!(#template #(, #args)*))
    }

    pub fn span(&self) -> Span {
        self.span
    }
}

/// Reads `expr` or `expr:spec` from the inside of one `{..}`.
fn parse_arg(inner: &str, span: Span) -> syn::Result<Piece> {
    let parse = |s: &str| LitStr::new(s, span).parse::<Expr>();
    if inner.trim().is_empty() {
        return Err(syn::Error::new(
            span,
            "`{}` needs an expression inside, like `{name}`",
        ));
    }
    if let Ok(expr) = parse(inner) {
        super::check(&expr)?;
        return Ok(Piece::Arg {
            expr: Box::new(expr),
            spec: String::new(),
        });
    }
    // The spec starts at the last `:` that isn't part of a `::` path.
    let bytes = inner.as_bytes();
    let colon = (0..bytes.len()).rev().find(|&i| {
        bytes[i] == b':' && bytes.get(i + 1) != Some(&b':') && (i == 0 || bytes[i - 1] != b':')
    });
    if let Some(i) = colon
        && let Ok(expr) = parse(&inner[..i])
    {
        super::check(&expr)?;
        return Ok(Piece::Arg {
            expr: Box::new(expr),
            spec: inner[i + 1..].to_owned(),
        });
    }
    Err(syn::Error::new(
        span,
        format!(
            "`{{{inner}}}` in this format string isn't an expression, or an expression and a format spec"
        ),
    ))
}
