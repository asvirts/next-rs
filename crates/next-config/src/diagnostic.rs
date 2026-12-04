//! What a bad `next.toml` reports: the file, the line and column, and a
//! message in next.toml's words, with a did-you-mean for an unknown key.

use std::fmt;

/// A problem with `next.toml`. `Display` writes it as
/// `next.toml:3:1: unknown key `trailing_slashes`; did you mean
/// `trailing_slash`?`, the form compilers use, so editors and terminals can
/// jump to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    file: String,
    /// The 1-based line and column, when the problem has a place in the file.
    position: Option<(usize, usize)>,
    message: String,
}

impl Diagnostic {
    /// The file the problem is in, as given to the parser: `next.toml`.
    pub fn file(&self) -> &str {
        &self.file
    }

    /// The 1-based line the problem is on, if it has a place in the file.
    pub fn line(&self) -> Option<usize> {
        self.position.map(|(line, _)| line)
    }

    /// The 1-based column, in characters, the problem starts at, if it has a
    /// place in the file.
    pub fn column(&self) -> Option<usize> {
        self.position.map(|(_, column)| column)
    }

    /// What's wrong, without the place.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// The diagnostic for `error`, from parsing `source`, the text of `file`.
    pub(crate) fn from_toml(file: &str, source: &str, error: &toml::de::Error) -> Self {
        Self {
            file: file.to_owned(),
            position: error.span().map(|span| position(source, span.start)),
            message: message(error.message()),
        }
    }

    /// The diagnostic for a `file` that exists but can't be read.
    pub(crate) fn unreadable(file: &str, error: &std::io::Error) -> Self {
        Self {
            file: file.to_owned(),
            position: None,
            message: format!("couldn't read it: {error}"),
        }
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.position {
            Some((line, column)) => write!(f, "{}:{line}:{column}: {}", self.file, self.message),
            None => write!(f, "{}: {}", self.file, self.message),
        }
    }
}

impl std::error::Error for Diagnostic {}

/// The 1-based line and column of the byte `offset` in `source`.
fn position(source: &str, offset: usize) -> (usize, usize) {
    let offset = offset.min(source.len());
    let before = source.get(..offset).unwrap_or(source);
    let line = before.matches('\n').count() + 1;
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    let column = before[line_start..].chars().count() + 1;
    (line, column)
}

/// `serde`'s and `toml`'s message, in next.toml's words: keys, not fields,
/// and a did-you-mean for an unknown key or value.
fn message(raw: &str) -> String {
    let raw = raw.trim().lines().collect::<Vec<_>>().join("; ");
    if let Some(rest) = raw.strip_prefix("unknown field ") {
        return unknown("key", rest);
    }
    if let Some(rest) = raw.strip_prefix("unknown variant ") {
        return unknown("value", rest);
    }
    if let Some(rest) = raw.strip_prefix("missing field ") {
        return format!("missing key {rest}");
    }
    raw
}

/// The message for an unknown key or value, from the rest of serde's
/// message: "`x`, expected one of `a`, `b`", "`x`, expected `a`" or "`x`,
/// there are no fields".
fn unknown(what: &str, rest: &str) -> String {
    let (name, expected) = rest.split_once(", ").unwrap_or((rest, ""));
    let valid = quoted(expected);
    let bare = name.trim_matches('`');
    if valid.is_empty() {
        return format!("unknown {what} {name}; this table takes no keys yet");
    }
    match did_you_mean(bare, &valid) {
        Some(suggestion) => format!("unknown {what} {name}; did you mean `{suggestion}`?"),
        None => {
            let list = valid
                .iter()
                .map(|v| format!("`{v}`"))
                .collect::<Vec<_>>()
                .join(", ");
            format!("unknown {what} {name}; expected one of {list}")
        }
    }
}

/// The backquoted names in `text`.
fn quoted(text: &str) -> Vec<&str> {
    text.split('`').skip(1).step_by(2).collect()
}

/// The name in `valid` closest to `typo`, if one is close enough to be what
/// was meant.
pub(crate) fn did_you_mean<'a>(typo: &str, valid: &[&'a str]) -> Option<&'a str> {
    let limit = typo.chars().count().max(3) / 3;
    valid
        .iter()
        .map(|name| (distance(typo, name), *name))
        .filter(|(d, _)| *d <= limit)
        .min_by_key(|(d, _)| *d)
        .map(|(_, name)| name)
}

/// The candidate closest to `text`, however far: what a did-you-mean names
/// when something must have meant one of `candidates`, such as the route a
/// path pattern that matches none was meant for. `None` with no candidates.
pub fn closest<'a>(text: &str, candidates: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    candidates
        .into_iter()
        .min_by_key(|candidate| distance(text, candidate))
}

/// The edit distance between `a` and `b`, where swapping two neighbouring
/// characters counts as one edit (optimal string alignment).
fn distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut rows = vec![vec![0; b.len() + 1]; a.len() + 1];
    for (i, row) in rows.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in rows[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (rows[i - 1][j] + 1)
                .min(rows[i][j - 1] + 1)
                .min(rows[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(rows[i - 2][j - 2] + 1);
            }
            rows[i][j] = best;
        }
    }
    rows[a.len()][b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_count_lines_and_characters_from_one() {
        assert_eq!(position("a = 1\nbé = 2\n", 0), (1, 1));
        assert_eq!(position("a = 1\nbé = 2\n", 6), (2, 1));
        assert_eq!(position("a = 1\nbé = 2\n", 10), (2, 4));
    }

    #[test]
    fn transpositions_are_one_edit() {
        assert_eq!(distance("prot", "port"), 1);
        assert_eq!(distance("trailing_slashes", "trailing_slash"), 2);
        assert_eq!(distance("", "abc"), 3);
    }
}
