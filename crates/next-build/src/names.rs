//! The names generated code uses: module identifiers from folder and file
//! names, `Route` variant names and encoded URL paths.

/// The Rust module name for a folder or file name: brackets, dots and
/// parentheses dropped (`(shop)` → `shop`, `[...rest]` → `rest`), other
/// characters that can't appear in an identifier turned into `_`, and
/// lowercased. `None` if nothing usable is left.
pub(crate) fn module(name: &str) -> Option<String> {
    let cleaned: String = name
        .chars()
        .filter(|c| !matches!(c, '(' | ')' | '[' | ']' | '.'))
        .map(|c| {
            if c.is_alphanumeric() || c == '_' {
                c.to_lowercase().next().unwrap_or(c)
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() || cleaned == "_" {
        return None;
    }
    Some(ident(cleaned))
}

/// The `Route` variant name for a page whose static URL segments are
/// `segments`: each word of each segment capitalised and joined
/// (`docs/getting-started` → `DocsGettingStarted`), and `Home` for the root.
/// `None` if that isn't an identifier.
pub(crate) fn variant(segments: &[String]) -> Option<String> {
    if segments.is_empty() {
        return Some("Home".to_owned());
    }
    let mut name = String::new();
    for word in segments
        .iter()
        .flat_map(|s| s.split(|c: char| !c.is_alphanumeric()))
    {
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            name.extend(first.to_uppercase());
            name.push_str(chars.as_str());
        }
    }
    let starts_well = name.chars().next().is_some_and(char::is_alphabetic);
    starts_well.then_some(name)
}

/// The encoded URL path for `segments`, as `Route`'s `Display` writes it.
pub(crate) fn url_path(segments: &[String]) -> String {
    if segments.is_empty() {
        return "/".to_owned();
    }
    let mut path = String::new();
    for segment in segments {
        path.push('/');
        for byte in segment.bytes() {
            // RFC 3986 `pchar`, less `%`: everything else is encoded.
            if byte.is_ascii_alphanumeric() || b"-._~!$&'()*+,;=:@".contains(&byte) {
                path.push(byte as char);
            } else {
                path.push_str(&format!("%{byte:02X}"));
            }
        }
    }
    path
}

/// `name` as an identifier: a leading digit gets a `_` in front, and a
/// keyword becomes a raw identifier (or gets a trailing `_` where a raw one
/// isn't allowed).
fn ident(name: String) -> String {
    if name.starts_with(|c: char| c.is_ascii_digit()) {
        return format!("_{name}");
    }
    match name.as_str() {
        "crate" | "self" | "super" => format!("{name}_"),
        "as" | "async" | "await" | "break" | "const" | "continue" | "dyn" | "else" | "enum"
        | "extern" | "false" | "fn" | "for" | "gen" | "if" | "impl" | "in" | "let" | "loop"
        | "match" | "mod" | "move" | "mut" | "pub" | "ref" | "return" | "static" | "struct"
        | "trait" | "true" | "type" | "unsafe" | "use" | "where" | "while" | "abstract"
        | "become" | "box" | "do" | "final" | "macro" | "override" | "priv" | "try" | "typeof"
        | "unsized" | "virtual" | "yield" => format!("r#{name}"),
        _ => name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segs(s: &[&str]) -> Vec<String> {
        s.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn module_names_are_cleaned_up() {
        assert_eq!(module("(shop)").as_deref(), Some("shop"));
        assert_eq!(
            module("getting-started").as_deref(),
            Some("getting_started")
        );
        assert_eq!(module("_components").as_deref(), Some("_components"));
        assert_eq!(module("[...rest]").as_deref(), Some("rest"));
        assert_eq!(module("[[...rest]]").as_deref(), Some("rest"));
        assert_eq!(module("About").as_deref(), Some("about"));
        assert_eq!(module("2024").as_deref(), Some("_2024"));
        assert_eq!(module("type").as_deref(), Some("r#type"));
        assert_eq!(module("self").as_deref(), Some("self_"));
        assert_eq!(module("()"), None);
        assert_eq!(module("-"), None);
    }

    #[test]
    fn variant_names_are_pascal_case_of_the_url() {
        assert_eq!(variant(&[]).as_deref(), Some("Home"));
        assert_eq!(variant(&segs(&["about"])).as_deref(), Some("About"));
        assert_eq!(
            variant(&segs(&["docs", "getting-started"])).as_deref(),
            Some("DocsGettingStarted")
        );
        assert_eq!(
            variant(&segs(&["blog", "2024"])).as_deref(),
            Some("Blog2024")
        );
        assert_eq!(variant(&segs(&["2024"])), None);
    }

    #[test]
    fn url_paths_are_encoded() {
        assert_eq!(url_path(&[]), "/");
        assert_eq!(
            url_path(&segs(&["docs", "getting-started"])),
            "/docs/getting-started"
        );
        assert_eq!(url_path(&segs(&["café"])), "/caf%C3%A9");
        assert_eq!(url_path(&segs(&["a b%"])), "/a%20b%25");
    }
}
