//! The app's `.env` files: which ones each [`Mode`] reads, in Next's order,
//! and how they're parsed and their `${VAR}` references expanded.
//! `cargo next` loads them into the server's environment and `next-test` into
//! the Test Platform's Env, so both read them the same way.
//!
//! A reference resolves to the value `next::env` would give: the real
//! environment's, else the one from the file of highest precedence, which
//! may be any of the mode's files, above or below the reference.

use std::path::Path;

use crate::Mode;

impl Mode {
    /// The `.env` files this mode reads, highest precedence first, as Next's
    /// `@next/env` orders them: `.env.$mode.local`, `.env.local`,
    /// `.env.$mode`, `.env`. Tests skip `.env.local`, so they don't depend on
    /// the machine they run on.
    pub fn env_files(self) -> &'static [&'static str] {
        match self {
            Mode::Development => &[
                ".env.development.local",
                ".env.local",
                ".env.development",
                ".env",
            ],
            Mode::Production => &[
                ".env.production.local",
                ".env.local",
                ".env.production",
                ".env",
            ],
            Mode::Test => &[".env.test.local", ".env.test", ".env"],
        }
    }
}

/// What [`load`] read from an app's `.env` files: which files exist, and
/// every definition in them, unexpanded until a value is asked for, so the
/// caller decides what the real environment is.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct EnvFiles {
    /// The files that exist, highest precedence first.
    pub files: Vec<&'static str>,
    /// Every definition in the files, files highest precedence first and
    /// each file's lines in order.
    defs: Vec<Definition>,
}

/// One `KEY=value` line of a `.env` file.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Definition {
    /// The index in [`EnvFiles::files`] of the file it's in.
    file: usize,
    key: String,
    /// The value as written, quotes removed.
    value: String,
    /// Whether `$` references in the value are expanded: false in `'` quotes.
    expands: bool,
}

impl EnvFiles {
    /// The value the files give `name`, expanded, or `None` if no file sets
    /// it. `real` is the real environment: references read it before the
    /// files. Whether `real` also sets `name` isn't checked: the caller lets
    /// the real environment win over every file.
    pub fn var(&self, name: &str, real: impl Fn(&str) -> Option<String>) -> Option<String> {
        Expander::new(&self.defs, &real).definition(name)
    }

    /// Every variable the files set, each once with its value from the file
    /// of highest precedence, expanded as [`var`](Self::var) expands it, in
    /// the order they first appear, files highest precedence first.
    pub fn vars(&self, real: impl Fn(&str) -> Option<String>) -> Vec<(String, String)> {
        let mut expander = Expander::new(&self.defs, &real);
        let mut vars: Vec<(String, String)> = Vec::new();
        for def in &self.defs {
            if vars.iter().any(|(k, _)| *k == def.key) {
                continue;
            }
            let value = expander.definition(&def.key).unwrap_or_default();
            vars.push((def.key.clone(), value));
        }
        vars
    }
}

/// Reads the `.env` files `mode` reads from the app folder `dir`. A missing
/// file is skipped; one that can't be read is an error naming it. Values are
/// expanded when they're read out of the result, against a real environment
/// the caller gives.
pub fn load(dir: &Path, mode: Mode) -> Result<EnvFiles, String> {
    let mut loaded = EnvFiles::default();
    for &name in mode.env_files() {
        let path = dir.join(name);
        let source = match std::fs::read_to_string(&path) {
            Ok(source) => source,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("couldn't read {}: {e}", path.display())),
        };
        let file = loaded.files.len();
        loaded.files.push(name);
        loaded.defs.extend(definitions(&source, file));
    }
    Ok(loaded)
}

/// The line the dev and production servers' banners list the loaded `.env`
/// files on, as `next dev` and `next start` do, highest precedence first:
/// `  - Environments: .env.local, .env`. `None` when no file was loaded.
pub fn banner_line<S: AsRef<str>>(files: &[S]) -> Option<String> {
    if files.is_empty() {
        return None;
    }
    let names: Vec<&str> = files.iter().map(AsRef::as_ref).collect();
    Some(format!("  - Environments: {}", names.join(", ")))
}

/// Parses the text of a `.env` file into its variables, in order, the way
/// Next's dotenv does, and expands their references as Next's
/// dotenv-expand does:
///
/// - `KEY=value` (or `KEY: value`), with an optional `export ` before it;
/// - an unquoted value runs to the end of the line or a `#`, trimmed, so it
///   may hold spaces;
/// - a value in `'`, `"` or `` ` `` quotes is taken as written and may span
///   lines; in `"` quotes, `\n` and `\r` become a newline and a return;
/// - `#` starts a comment, and lines that set nothing are skipped;
/// - outside `'` quotes, `$VAR` and `${VAR}` become `VAR`'s value, or
///   nothing when it's unset; `${VAR:-default}` becomes `default` when `VAR`
///   is unset or empty, and `${VAR-default}` only when it's unset. `\$` is a
///   literal `$`.
///
/// A reference reads `real`, the real environment, first, then the file,
/// whose variables may be defined above or below it. A variable that refers
/// to itself gets the value it overrides. When a file sets a variable twice,
/// the later value wins.
pub fn parse(source: &str, real: impl Fn(&str) -> Option<String>) -> Vec<(String, String)> {
    EnvFiles {
        files: Vec::new(),
        defs: definitions(source, 0),
    }
    .vars(real)
}

/// The definitions in the text of the `.env` file at index `file`, in order.
fn definitions(source: &str, file: usize) -> Vec<Definition> {
    let source = source.replace("\r\n", "\n");
    let mut defs = Vec::new();
    let mut rest = source.as_str();
    while !rest.is_empty() {
        let (def, after) = parse_line(rest);
        rest = after;
        if let Some((key, value, expands)) = def {
            defs.push(Definition {
                file,
                key,
                value,
                expands,
            });
        }
    }
    defs
}

/// A variable set by a line: its key, its value as written, and whether its
/// value expands.
type Line = (String, String, bool);

/// Parses the variable at the start of `s`, if one is set there, and returns
/// it with the text after it.
fn parse_line(s: &str) -> (Option<Line>, &str) {
    let s = s.trim_start();
    let s = match s.strip_prefix("export") {
        Some(rest) if rest.starts_with([' ', '\t']) => rest.trim_start_matches([' ', '\t']),
        _ => s,
    };
    let key_len = s
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-'))
        .unwrap_or(s.len());
    if key_len == 0 {
        return (None, skip_line(s));
    }
    let (key, s) = s.split_at(key_len);
    let s = s.trim_start_matches([' ', '\t']);
    let s = if let Some(rest) = s.strip_prefix('=') {
        rest
    } else if let Some(rest) = s.strip_prefix(':')
        && rest.starts_with(char::is_whitespace)
    {
        rest
    } else {
        return (None, skip_line(s));
    };
    let s = s.trim_start_matches([' ', '\t']);

    if let Some(quote) = s.chars().next().filter(|c| matches!(c, '\'' | '"' | '`'))
        && let Some(end) = closing_quote(&s[1..], quote)
    {
        let mut value = s[1..1 + end].to_owned();
        if quote == '"' {
            value = value.replace("\\n", "\n").replace("\\r", "\r");
        }
        // Anything after the closing quote on its line is a comment.
        let expands = quote != '\'';
        return (
            Some((key.to_owned(), value, expands)),
            skip_line(&s[end + 2..]),
        );
    }
    let line = s.split('\n').next().unwrap_or("");
    let value = line.split('#').next().unwrap_or("").trim();
    (Some((key.to_owned(), value.to_owned(), true)), skip_line(s))
}

/// The text after the end of `s`'s first line.
fn skip_line(s: &str) -> &str {
    s.split_once('\n').map_or("", |(_, rest)| rest)
}

/// Where the `quote` that closes a value starts in `s`, skipping quotes
/// escaped with a backslash.
fn closing_quote(s: &str, quote: char) -> Option<usize> {
    let mut escaped = false;
    for (i, c) in s.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            c if c == quote => return Some(i),
            _ => {}
        }
    }
    None
}

/// Expands the values of a set of definitions, following references from one
/// to another.
struct Expander<'a, R> {
    defs: &'a [Definition],
    real: &'a R,
    /// The definitions being expanded, outermost first: a reference to one
    /// of their keys gets the value that definition overrides, so a cycle
    /// ends.
    stack: Vec<usize>,
}

impl<'a, R: Fn(&str) -> Option<String>> Expander<'a, R> {
    fn new(defs: &'a [Definition], real: &'a R) -> Self {
        Self {
            defs,
            real,
            stack: Vec::new(),
        }
    }

    /// The value `name` resolves to in a reference: the real environment's,
    /// then the files'.
    fn resolve(&mut self, name: &str) -> Option<String> {
        (self.real)(name).or_else(|| self.definition(name))
    }

    /// The expanded value of the definition of `name` that wins, skipping
    /// any being expanded and the ones they override.
    fn definition(&mut self, name: &str) -> Option<String> {
        // Highest precedence first: the file of highest precedence, then
        // within a file the later line.
        let mut candidates: Vec<usize> = (0..self.defs.len())
            .filter(|&i| self.defs[i].key == name)
            .collect();
        candidates.sort_by_key(|&i| (self.defs[i].file, std::cmp::Reverse(i)));
        let first = candidates
            .iter()
            .rposition(|i| self.stack.contains(i))
            .map_or(0, |p| p + 1);
        let &i = candidates.get(first)?;
        let def = &self.defs[i];
        if !def.expands {
            return Some(def.value.clone());
        }
        self.stack.push(i);
        let value = self.expand(&def.value);
        self.stack.pop();
        Some(value)
    }

    /// `text` with its references replaced and its `\$` escapes resolved.
    fn expand(&mut self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(at) = rest.find(['\\', '$']) {
            out.push_str(&rest[..at]);
            rest = &rest[at..];
            if let Some(after) = rest.strip_prefix("\\$") {
                out.push('$');
                rest = after;
            } else if let Some(after) = rest.strip_prefix('\\') {
                out.push('\\');
                rest = after;
            } else if let Some((value, after)) = self.reference(&rest[1..]) {
                out.push_str(&value);
                rest = after;
            } else {
                out.push('$');
                rest = &rest[1..];
            }
        }
        out.push_str(rest);
        out
    }

    /// The value of the reference that `s`, the text after a `$`, starts
    /// with, and the text after it; `None` if `s` starts no reference.
    fn reference<'s>(&mut self, s: &'s str) -> Option<(String, &'s str)> {
        let Some(braced) = s.strip_prefix('{') else {
            let len = name_len(s);
            if len == 0 {
                return None;
            }
            let value = self.resolve(&s[..len]).unwrap_or_default();
            return Some((value, &s[len..]));
        };
        let close = closing_brace(braced)?;
        let (inner, after) = (&braced[..close], &braced[close + 1..]);
        let len = name_len(inner);
        if len == 0 {
            return None;
        }
        let (name, op) = inner.split_at(len);
        let value = self.resolve(name);
        let value = if op.is_empty() {
            value.unwrap_or_default()
        } else if let Some(default) = op.strip_prefix(":-") {
            value
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| self.expand(default))
        } else {
            // `${VAR-default}`; anything else after the name starts no
            // reference.
            let default = op.strip_prefix('-')?;
            value.unwrap_or_else(|| self.expand(default))
        };
        Some((value, after))
    }
}

/// The length of the variable name `s` starts with: a letter or `_`, then
/// letters, digits and `_`. 0 if it starts with none.
fn name_len(s: &str) -> usize {
    if !s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
        return 0;
    }
    s.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(s.len())
}

/// Where the `}` that closes a `${` starts in `s`, the text after the `{`,
/// counting the braces of nested `${...}` references.
fn closing_brace(s: &str) -> Option<usize> {
    let mut depth = 0;
    for (i, c) in s.char_indices() {
        match c {
            '{' => depth += 1,
            '}' if depth == 0 => return Some(i),
            '}' => depth -= 1,
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A real environment with `vars` in it.
    fn real<'a>(vars: &'a [(&str, &str)]) -> impl Fn(&str) -> Option<String> + 'a {
        |name| {
            vars.iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| (*v).to_owned())
        }
    }

    /// The value `source` gives `name`, with no real environment.
    fn value(source: &str, name: &str) -> String {
        value_with(source, name, &[])
    }

    fn value_with(source: &str, name: &str, env: &[(&str, &str)]) -> String {
        parse(source, real(env))
            .into_iter()
            .find(|(k, _)| k == name)
            .unwrap_or_else(|| panic!("{name} isn't set by {source:?}"))
            .1
    }

    #[test]
    fn braced_and_bare_references_expand() {
        let source = "HOST=db\nBRACED=postgres://${HOST}/app\nBARE=postgres://$HOST/app\n";
        assert_eq!(value(source, "BRACED"), "postgres://db/app");
        assert_eq!(value(source, "BARE"), "postgres://db/app");
    }

    #[test]
    fn a_bare_reference_ends_at_the_first_character_a_name_cant_hold() {
        let source = "A=x\nB=$A.$A-${A}y\nC=$Ay\n";
        assert_eq!(value(source, "B"), "x.x-xy");
        assert_eq!(value(source, "C"), "");
    }

    #[test]
    fn an_undefined_reference_is_empty() {
        assert_eq!(value("A=[${NOPE}][$NOPE]", "A"), "[][]");
    }

    #[test]
    fn colon_dash_defaults_when_unset_or_empty() {
        let source = "EMPTY=\nSET=x\nA=${NOPE:-d}\nB=${EMPTY:-d}\nC=${SET:-d}\n";
        assert_eq!(value(source, "A"), "d");
        assert_eq!(value(source, "B"), "d");
        assert_eq!(value(source, "C"), "x");
    }

    #[test]
    fn dash_defaults_only_when_unset() {
        let source = "EMPTY=\nSET=x\nA=${NOPE-d}\nB=${EMPTY-d}\nC=${SET-d}\n";
        assert_eq!(value(source, "A"), "d");
        assert_eq!(value(source, "B"), "");
        assert_eq!(value(source, "C"), "x");
    }

    #[test]
    fn a_default_may_hold_a_reference() {
        let source = "FALLBACK=f\nA=${NOPE:-${FALLBACK}/x}\nB=${NOPE:-}\n";
        assert_eq!(value(source, "A"), "f/x");
        assert_eq!(value(source, "B"), "");
    }

    #[test]
    fn a_backslash_dollar_is_a_literal_dollar() {
        let source = "A=x\nB=\\$A costs \\${A}\nC=\"\\$A\"\n";
        assert_eq!(value(source, "B"), "$A costs ${A}");
        assert_eq!(value(source, "C"), "$A");
    }

    #[test]
    fn a_dollar_that_starts_no_reference_is_kept() {
        let source = "A=$ 5$\nB=${unclosed\nC=$1\n";
        assert_eq!(value(source, "A"), "$ 5$");
        assert_eq!(value(source, "B"), "${unclosed");
        assert_eq!(value(source, "C"), "$1");
    }

    #[test]
    fn double_quoted_and_backtick_values_expand_and_single_quoted_ones_dont() {
        let source = "A=x\nD=\"${A} $A\"\nB=`${A}`\nS='${A} $A \\$A'\n";
        assert_eq!(value(source, "D"), "x x");
        assert_eq!(value(source, "B"), "x");
        assert_eq!(value(source, "S"), "${A} $A \\$A");
    }

    #[test]
    fn references_chain() {
        let source = "A=a\nB=${A}b\nC=${B}c\n";
        assert_eq!(value(source, "C"), "abc");
    }

    #[test]
    fn a_reference_may_point_further_down_the_file() {
        assert_eq!(value("A=${B}\nB=b\n", "A"), "b");
    }

    #[test]
    fn a_value_isnt_expanded_twice() {
        let source = "A='$B'\nB=b\nC=${A}\n";
        assert_eq!(value(source, "C"), "$B");
        assert_eq!(value_with("C=${A}\n", "C", &[("A", "$B")]), "$B");
    }

    #[test]
    fn a_variable_that_refers_to_itself_extends_the_value_it_overrides() {
        let source = "PATH_LIST=a\nPATH_LIST=${PATH_LIST}:b\nPATH_LIST=$PATH_LIST:c\n";
        assert_eq!(value(source, "PATH_LIST"), "a:b:c");
        assert_eq!(value("ALONE=[${ALONE}]", "ALONE"), "[]");
    }

    #[test]
    fn a_cycle_ends_in_an_empty_value() {
        let source = "A=a${B}\nB=b${A}\n";
        assert_eq!(value(source, "A"), "ab");
        assert_eq!(value(source, "B"), "ba");
    }

    #[test]
    fn the_real_environment_is_used_for_references_over_the_files() {
        let source = "HOST=file\nURL=http://${HOST}/\n";
        assert_eq!(
            value_with(source, "URL", &[("HOST", "real")]),
            "http://real/"
        );
        assert_eq!(value_with(source, "URL", &[]), "http://file/");
    }

    /// An app folder holding `files`, each a name and its text.
    fn app(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (name, source) in files {
            std::fs::write(dir.path().join(name), source).unwrap();
        }
        dir
    }

    #[test]
    fn references_resolve_across_files_to_the_value_of_highest_precedence() {
        let dir = app(&[
            (
                ".env",
                "HOST=from-env\nPORT=5432\nURL=pg://${HOST}:${PORT}\n",
            ),
            (".env.test", "HOST=from-env-test\nLOCAL=${PORT}\n"),
        ]);
        let loaded = load(dir.path(), Mode::Test).unwrap();
        let none = |_: &str| None;
        assert_eq!(
            loaded.var("URL", none).as_deref(),
            Some("pg://from-env-test:5432")
        );
        assert_eq!(loaded.var("LOCAL", none).as_deref(), Some("5432"));
        assert_eq!(loaded.var("NOPE", none), None);
        assert_eq!(
            loaded.vars(real(&[("PORT", "1")])),
            [
                ("HOST".to_owned(), "from-env-test".to_owned()),
                ("LOCAL".to_owned(), "1".to_owned()),
                ("PORT".to_owned(), "5432".to_owned()),
                ("URL".to_owned(), "pg://from-env-test:1".to_owned()),
            ]
        );
    }

    #[test]
    fn a_variable_that_refers_to_itself_extends_the_value_of_a_lower_file() {
        let dir = app(&[
            (".env", "FLAGS=base\n"),
            (".env.test", "FLAGS=${FLAGS},test\n"),
            (".env.test.local", "FLAGS=${FLAGS},local\n"),
        ]);
        let loaded = load(dir.path(), Mode::Test).unwrap();
        assert_eq!(
            loaded.var("FLAGS", |_| None).as_deref(),
            Some("base,test,local")
        );
    }
}
