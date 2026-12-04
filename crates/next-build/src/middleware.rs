//! `middleware.rs` beside `app/`: whether the app has one, and its
//! `MATCHER`, read with a `syn` scan of the file (ADR-0004's amendment) and
//! checked against the app's routes.

use std::path::{Path, PathBuf};

use next_config::{PathPattern, RouteSegment};
use proc_macro2::Span;
use syn::spanned::Spanned;

/// The file's name, beside `app/`.
pub(crate) const FILE_NAME: &str = "middleware.rs";

/// The app's `middleware.rs`.
pub(crate) struct Middleware {
    pub path: PathBuf,
    /// Its `MATCHER`, if it has one: each pattern, with where it's written.
    pub matcher: Option<Vec<Pattern>>,
}

/// One pattern of `MATCHER`, parsed, with its place in the file.
pub(crate) struct Pattern {
    pattern: PathPattern,
    line: usize,
    column: usize,
}

/// A page or route handler a pattern may match: its Segments, how it's
/// written in pattern syntax, such as `/blog/:slug`, and its file.
pub(crate) struct Route {
    pub segments: Vec<RouteSegment>,
    pub pattern: String,
    pub file: PathBuf,
}

/// Reads `middleware.rs` in `app_root`, the folder `app/` is in, if there
/// is one. Only `MATCHER` is read. A file that doesn't parse is left for
/// rustc to report, as though it had none.
pub(crate) fn scan(app_root: &Path) -> Result<Option<Middleware>, String> {
    let path = app_root.join(FILE_NAME);
    if !path.is_file() {
        return Ok(None);
    }
    let source = std::fs::read_to_string(&path)
        .map_err(|e| format!("couldn't read {}: {e}", path.display()))?;
    let Ok(file) = syn::parse_file(&source) else {
        return Ok(Some(Middleware {
            path,
            matcher: None,
        }));
    };
    let matcher = matcher(&path, &file)?;
    Ok(Some(Middleware { path, matcher }))
}

/// The patterns of the top-level `MATCHER` in `file`, if there is one.
fn matcher(path: &Path, file: &syn::File) -> Result<Option<Vec<Pattern>>, String> {
    let at = |span: Span| {
        let start = span.start();
        format!("{}:{}:{}", path.display(), start.line, start.column + 1)
    };
    let mut found = None;
    for item in &file.items {
        match item {
            syn::Item::Const(item) if item.ident == "MATCHER" => found = Some(item),
            syn::Item::Static(item) if item.ident == "MATCHER" => {
                return Err(format!(
                    "{}: `MATCHER` must be a `pub const`, not a `static`, as in \
                     `pub const MATCHER: &[&str] = &[\"/dashboard/:path*\"];`",
                    at(item.ident.span())
                ));
            }
            _ => {}
        }
    }
    let Some(item) = found else {
        return Ok(None);
    };
    if !matches!(item.vis, syn::Visibility::Public(_)) {
        return Err(format!(
            "{}: `MATCHER` must be `pub`, as in `pub const MATCHER: &[&str] = \
             &[\"/dashboard/:path*\"];`",
            at(item.ident.span())
        ));
    }
    let not_literal = |span: Span| {
        format!(
            "{}: `MATCHER` must be a list of string literals, such as \
             `&[\"/dashboard/:path*\"]`, so the build can check it against the app's routes; \
             it can't use constants, macros or other expressions",
            at(span)
        )
    };
    let syn::Expr::Reference(reference) = &*item.expr else {
        return Err(not_literal(item.expr.span()));
    };
    let syn::Expr::Array(array) = &*reference.expr else {
        return Err(not_literal(reference.expr.span()));
    };
    if array.elems.is_empty() {
        return Err(format!(
            "{}: `MATCHER` is empty, so middleware would never run; list the paths it runs on, \
             or remove `MATCHER` to run it on every path",
            at(array.span())
        ));
    }
    let mut patterns = Vec::new();
    for element in &array.elems {
        let syn::Expr::Lit(syn::ExprLit {
            lit: syn::Lit::Str(lit),
            ..
        }) = element
        else {
            return Err(not_literal(element.span()));
        };
        let pattern = PathPattern::parse(&lit.value())
            .map_err(|e| format!("{}: in `MATCHER`, {e}", at(lit.span())))?;
        let start = lit.span().start();
        patterns.push(Pattern {
            pattern,
            line: start.line,
            column: start.column + 1,
        });
    }
    Ok(Some(patterns))
}

/// Checks that each pattern of `middleware`'s `MATCHER` can match one of
/// `routes`, the app's pages and route handlers, so a typo can't leave a
/// section of the site unguarded. A pattern that matches none gets a
/// did-you-mean naming the closest route.
pub(crate) fn check(middleware: &Middleware, routes: &[Route]) -> Result<(), String> {
    let Some(matcher) = &middleware.matcher else {
        return Ok(());
    };
    let mut errors = Vec::new();
    for pattern in matcher {
        if routes
            .iter()
            .any(|route| pattern.pattern.can_match(&route.segments))
        {
            continue;
        }
        let mut message = format!(
            "{}:{}:{}: the `MATCHER` pattern `{}` matches no page or route handler",
            middleware.path.display(),
            pattern.line,
            pattern.column,
            pattern.pattern
        );
        let closest = next_config::closest(
            pattern.pattern.as_str(),
            routes.iter().map(|route| route.pattern.as_str()),
        );
        if let Some(route) = closest.and_then(|c| routes.iter().find(|r| r.pattern == c)) {
            message.push_str(&format!(
                "; did you mean `{}` ({})?",
                route.pattern,
                route.file.display()
            ));
        }
        errors.push(message);
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan_source(source: &str) -> Result<Option<Vec<String>>, String> {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(FILE_NAME), source).unwrap();
        let middleware = scan(dir.path())?.expect("a middleware.rs");
        Ok(middleware.matcher.map(|patterns| {
            patterns
                .iter()
                .map(|p| format!("{}@{}:{}", p.pattern, p.line, p.column))
                .collect()
        }))
    }

    #[test]
    fn matcher_is_read_with_where_each_pattern_is() {
        let source = "pub fn middleware() {}\n\npub const MATCHER: &[&str] = &[\n    \
                      \"/dashboard/:path*\",\n    \"/api/:rest+\",\n];\n";
        assert_eq!(
            scan_source(source).unwrap(),
            Some(vec![
                "/dashboard/:path*@4:5".to_owned(),
                "/api/:rest+@5:5".to_owned()
            ])
        );
    }

    #[test]
    fn without_matcher_or_parsing_there_is_none() {
        assert_eq!(scan_source("pub fn middleware() {}").unwrap(), None);
        assert_eq!(scan_source("pub fn middleware( {").unwrap(), None);
        // One in a nested module isn't the file's.
        assert_eq!(
            scan_source("mod x { pub const MATCHER: &[&str] = &[X]; }").unwrap(),
            None
        );
    }

    #[test]
    fn matcher_must_be_a_pub_const_list_of_string_literals() {
        for (source, expected) in [
            (
                "pub const MATCHER: &[&str] = PATHS;",
                "must be a list of string literals",
            ),
            (
                "pub const MATCHER: &[&str] = &[PATH];",
                "must be a list of string literals",
            ),
            (
                "pub const MATCHER: &[&str] = &[concat!(\"/a\")];",
                "must be a list of string literals",
            ),
            (
                "pub static MATCHER: &[&str] = &[\"/a\"];",
                "must be a `pub const`, not a `static`",
            ),
            ("const MATCHER: &[&str] = &[\"/a\"];", "must be `pub`"),
            ("pub const MATCHER: &[&str] = &[];", "`MATCHER` is empty"),
            (
                "pub const MATCHER: &[&str] = &[\"/a/\"];",
                "in `MATCHER`, `/a/` ends in `/`",
            ),
        ] {
            let err = scan_source(source).unwrap_err();
            assert!(err.contains(expected), "{source}: {err}");
            assert!(err.contains("middleware.rs:1:"), "{source}: {err}");
        }
    }

    #[test]
    fn a_pattern_that_matches_no_route_names_the_closest() {
        let route = |pattern: &str, segments: Vec<RouteSegment>, file: &str| Route {
            segments,
            pattern: pattern.to_owned(),
            file: file.into(),
        };
        let routes = [
            route("/", vec![], "app/page.rs"),
            route(
                "/dashboard",
                vec![RouteSegment::Static("dashboard".to_owned())],
                "app/dashboard/page.rs",
            ),
        ];
        let middleware = |pattern: &str| Middleware {
            path: "middleware.rs".into(),
            matcher: Some(vec![Pattern {
                pattern: PathPattern::parse(pattern).unwrap(),
                line: 3,
                column: 7,
            }]),
        };
        assert!(check(&middleware("/dashboard/:path*"), &routes).is_ok());
        assert_eq!(
            check(&middleware("/dashbord/:path*"), &routes).unwrap_err(),
            "middleware.rs:3:7: the `MATCHER` pattern `/dashbord/:path*` matches no page or \
             route handler; did you mean `/dashboard` (app/dashboard/page.rs)?"
        );
    }
}
