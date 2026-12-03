//! The app's `.env` files: which ones each [`Mode`] reads, in Next's order,
//! and how they're parsed. `cargo next` loads them into the server's
//! environment and `next-test` into the Test Platform's Env, so both read
//! them the same way.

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

/// What [`load`] read from an app's `.env` files.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct EnvFiles {
    /// Every variable the files set, each once, with the value from the
    /// file of highest precedence.
    pub vars: Vec<(String, String)>,
    /// The files that exist, highest precedence first.
    pub files: Vec<&'static str>,
}

/// Reads the `.env` files `mode` reads from the app folder `dir`. A missing
/// file is skipped; one that can't be read is an error naming it. The real
/// environment isn't consulted: callers let it win over every file.
pub fn load(dir: &Path, mode: Mode) -> Result<EnvFiles, String> {
    let mut loaded = EnvFiles::default();
    for &name in mode.env_files() {
        let path = dir.join(name);
        let source = match std::fs::read_to_string(&path) {
            Ok(source) => source,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("couldn't read {}: {e}", path.display())),
        };
        loaded.files.push(name);
        for (key, value) in parse(&source) {
            if !loaded.vars.iter().any(|(k, _)| *k == key) {
                loaded.vars.push((key, value));
            }
        }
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
/// Next's dotenv does:
///
/// - `KEY=value` (or `KEY: value`), with an optional `export ` before it;
/// - an unquoted value runs to the end of the line or a `#`, trimmed, so it
///   may hold spaces;
/// - a value in `'`, `"` or `` ` `` quotes is taken as written and may span
///   lines; in `"` quotes, `\n` and `\r` become a newline and a return;
/// - `#` starts a comment, and lines that set nothing are skipped.
///
/// When a file sets a variable twice, the later value wins. `${VAR}`
/// references aren't expanded.
pub fn parse(source: &str) -> Vec<(String, String)> {
    let source = source.replace("\r\n", "\n");
    let mut vars: Vec<(String, String)> = Vec::new();
    let mut rest = source.as_str();
    while !rest.is_empty() {
        let (var, after) = parse_line(rest);
        rest = after;
        if let Some((key, value)) = var {
            match vars.iter_mut().find(|(k, _)| *k == key) {
                Some(existing) => existing.1 = value,
                None => vars.push((key, value)),
            }
        }
    }
    vars
}

/// Parses the variable at the start of `s`, if one is set there, and returns
/// it with the text after it.
fn parse_line(s: &str) -> (Option<(String, String)>, &str) {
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
        return (Some((key.to_owned(), value)), skip_line(&s[end + 2..]));
    }
    let line = s.split('\n').next().unwrap_or("");
    let value = line.split('#').next().unwrap_or("").trim();
    (Some((key.to_owned(), value.to_owned())), skip_line(s))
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
