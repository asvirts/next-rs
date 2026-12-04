//! Path patterns: the syntax middleware's `MATCHER` and the URL rules share.
//!
//! A pattern is a path whose segments are literal text or a param that
//! takes the whole segment: `:name` matches one segment, `:name?` zero or
//! one, `:name*` zero or more and `:name+` one or more, as in Next. Next's
//! regex groups (`:id(\d+)`) aren't supported. Matching is case-sensitive,
//! as routing is, and works on percent-decoded segments, so a param captures
//! what the page's params would hold.
//!
//! One matcher serves the build and the server: build.rs checks with
//! [`PathPattern::can_match`] that each pattern can match one of the app's
//! routes, and the server matches requests with [`PathPattern::matches`].

use std::collections::BTreeSet;
use std::fmt;

/// A parsed path pattern, such as `/dashboard/:path*`. `Display` gives it as
/// written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathPattern {
    source: String,
    parts: Vec<Part>,
}

/// One segment of a pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Part {
    /// Text the segment must equal.
    Literal(String),
    /// A param, which captures what it matches.
    Param { name: String, repeat: Repeat },
}

/// How many segments a param matches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Repeat {
    /// `:name`: exactly one.
    One,
    /// `:name?`: zero or one.
    Optional,
    /// `:name*`: zero or more.
    ZeroOrMore,
    /// `:name+`: one or more.
    OneOrMore,
}

impl Repeat {
    fn min(self) -> usize {
        match self {
            Self::One | Self::OneOrMore => 1,
            Self::Optional | Self::ZeroOrMore => 0,
        }
    }

    fn max(self) -> Option<usize> {
        match self {
            Self::One | Self::Optional => Some(1),
            Self::ZeroOrMore | Self::OneOrMore => None,
        }
    }
}

/// What makes a path pattern invalid, in the pattern's words. `Display`
/// writes the message, which names the pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatternError {
    message: String,
}

impl fmt::Display for PatternError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for PatternError {}

/// What a param of a matching pattern captured: one segment, or the
/// segments a `*` or `+` param matched, percent-decoded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Capture {
    /// What a `:name` or `:name?` param matched.
    One(String),
    /// What a `:name*` or `:name+` param matched: at least one segment.
    Many(Vec<String>),
}

/// The params a matching pattern captured, in the pattern's order. A `?` or
/// `*` param that matched nothing isn't among them, as in Next.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Captures(Vec<(String, Capture)>);

impl Captures {
    /// What the param `name` captured, if it matched anything.
    pub fn get(&self, name: &str) -> Option<&Capture> {
        self.0.iter().find(|(n, _)| n == name).map(|(_, c)| c)
    }

    /// Every param that matched something, with what it captured, in the
    /// pattern's order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Capture)> {
        self.0
            .iter()
            .map(|(name, capture)| (name.as_str(), capture))
    }

    /// Whether no param matched anything.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// One Segment of an app's route, as build.rs sees it: what a pattern is
/// checked against with [`PathPattern::can_match`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RouteSegment {
    /// A plain folder, which matches its own name.
    Static(String),
    /// `[x]`: any one segment.
    Dynamic,
    /// `[...x]`: one or more segments.
    CatchAll,
    /// `[[...x]]`: zero or more segments.
    OptionalCatchAll,
}

impl PathPattern {
    /// Parses `source`, such as `/dashboard/:path*`.
    pub fn parse(source: &str) -> Result<Self, PatternError> {
        let error = |message: String| Err(PatternError { message });
        let Some(rest) = source.strip_prefix('/') else {
            return error(format!(
                "`{source}` doesn't start with `/`; a path pattern is a path such as \
                 `/dashboard/:path*`"
            ));
        };
        if rest.is_empty() {
            return Ok(Self {
                source: source.to_owned(),
                parts: Vec::new(),
            });
        }
        if let Some(trimmed) = source.strip_suffix('/') {
            return error(format!(
                "`{source}` ends in `/`; write it without, as `{trimmed}`, which matches both"
            ));
        }
        let mut parts = Vec::new();
        let mut names = BTreeSet::new();
        for segment in rest.split('/') {
            if segment.is_empty() {
                return error(format!(
                    "`{source}` has an empty segment; separate segments with one `/`"
                ));
            }
            let Some(param) = segment.strip_prefix(':') else {
                if segment.contains(['(', ')']) {
                    return error(format!(
                        "`{source}` uses a regex group, which next.rs doesn't support yet; use \
                         a param such as `:path*`"
                    ));
                }
                if let Some(c) = segment.chars().find(|c| ":*+?".contains(*c)) {
                    return error(format!(
                        "`{source}` has a segment, `{segment}`, that mixes text with `{c}`; a \
                         param takes a whole segment, as in `/post/:id`"
                    ));
                }
                parts.push(Part::Literal(segment.to_owned()));
                continue;
            };
            let end = param
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(param.len());
            let (name, after) = param.split_at(end);
            if name.is_empty() {
                return error(format!(
                    "`{source}` has a `:` with no param name after it; name it, as in `:id`"
                ));
            }
            let (repeat, after) = match after.chars().next() {
                Some('?') => (Repeat::Optional, &after[1..]),
                Some('*') => (Repeat::ZeroOrMore, &after[1..]),
                Some('+') => (Repeat::OneOrMore, &after[1..]),
                _ => (Repeat::One, after),
            };
            if after.starts_with('(') {
                return error(format!(
                    "`{source}` uses a regex group, which next.rs doesn't support yet; use \
                     `:{name}`, `:{name}?`, `:{name}*` or `:{name}+`"
                ));
            }
            if !after.is_empty() {
                let written = &segment[..segment.len() - after.len()];
                let prefix = &source[..source.len() - rest.len()];
                let before: String = rest
                    .split('/')
                    .take_while(|s| !std::ptr::eq(*s, segment))
                    .map(|s| format!("{s}/"))
                    .collect();
                return error(format!(
                    "`{source}` has `{after}` after the param `{written}`; a param takes a \
                     whole segment, as in `{prefix}{before}{written}`"
                ));
            }
            if !names.insert(name.to_owned()) {
                return error(format!(
                    "`{source}` uses the param `:{name}` twice; give each param its own name"
                ));
            }
            parts.push(Part::Param {
                name: name.to_owned(),
                repeat,
            });
        }
        Ok(Self {
            source: source.to_owned(),
            parts,
        })
    }

    /// The pattern as written.
    pub fn as_str(&self) -> &str {
        &self.source
    }

    /// What the pattern captures from the encoded request `path`, or `None`
    /// if it doesn't match. A `/` at the end of the path is ignored, so a
    /// pattern matches the same pages whatever `trailing_slash` says. A path
    /// with an empty segment, or one that doesn't decode to UTF-8, matches
    /// nothing. A `*` or `+` param matches as many segments as it can.
    pub fn matches(&self, path: &str) -> Option<Captures> {
        let rest = path.strip_prefix('/')?;
        let rest = match rest.strip_suffix('/') {
            // `//` is an empty segment, not `/` with a slash after it.
            Some("") => return None,
            Some(rest) => rest,
            None => rest,
        };
        let segments = if rest.is_empty() {
            Vec::new()
        } else {
            rest.split('/')
                .map(|s| if s.is_empty() { None } else { decode(s) })
                .collect::<Option<Vec<_>>>()?
        };
        let mut captures = Vec::new();
        match_parts(&self.parts, &segments, &mut captures).then_some(Captures(captures))
    }

    /// Whether some URL matches both this pattern and a route whose Segments
    /// are `route`, from the root down: what build.rs checks for every
    /// pattern, so one that matches no route fails the build.
    pub fn can_match(&self, route: &[RouteSegment]) -> bool {
        // Each side as a list of steps, each matching one segment or any
        // number of them, searched together: a state is how far along each
        // list a URL has got, and the URL exists if both can reach the end.
        let pattern: Vec<Step> = self.parts.iter().flat_map(Step::of_part).collect();
        let route: Vec<Step> = route.iter().flat_map(Step::of_route).collect();
        let mut seen = BTreeSet::new();
        let mut stack = vec![(0, 0)];
        while let Some((i, j)) = stack.pop() {
            if !seen.insert((i, j)) {
                continue;
            }
            if i == pattern.len() && j == route.len() {
                return true;
            }
            let p = pattern.get(i);
            let r = route.get(j);
            // A step that can match nothing can be skipped.
            if p.is_some_and(Step::skippable) {
                stack.push((i + 1, j));
            }
            if r.is_some_and(Step::skippable) {
                stack.push((i, j + 1));
            }
            // Or both take the next segment, if one segment can satisfy both.
            if let (Some(p), Some(r)) = (p, r)
                && p.accepts_with(r)
            {
                let next_i = if p.repeats() { i } else { i + 1 };
                let next_j = if r.repeats() { j } else { j + 1 };
                stack.push((next_i, next_j));
                if p.repeats() {
                    stack.push((i + 1, next_j));
                }
                if r.repeats() {
                    stack.push((next_i, j + 1));
                }
                if p.repeats() && r.repeats() {
                    stack.push((i + 1, j + 1));
                }
            }
        }
        false
    }
}

impl fmt::Display for PathPattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.source)
    }
}

/// Matches `parts` against all of `segments`, pushing what each param
/// captured. Repeated params try the most segments first.
fn match_parts(parts: &[Part], segments: &[String], captures: &mut Vec<(String, Capture)>) -> bool {
    let Some((part, rest)) = parts.split_first() else {
        return segments.is_empty();
    };
    match part {
        Part::Literal(text) => match segments.split_first() {
            Some((segment, others)) if segment == text => match_parts(rest, others, captures),
            _ => false,
        },
        Part::Param { name, repeat } => {
            let most = repeat.max().unwrap_or(segments.len()).min(segments.len());
            for taken in (repeat.min()..=most).rev() {
                let mark = captures.len();
                let (mine, others) = segments.split_at(taken);
                match (repeat, mine) {
                    (_, []) => {}
                    (Repeat::One | Repeat::Optional, [one]) => {
                        captures.push((name.clone(), Capture::One(one.clone())));
                    }
                    (_, many) => captures.push((name.clone(), Capture::Many(many.to_vec()))),
                }
                if match_parts(rest, others, captures) {
                    return true;
                }
                captures.truncate(mark);
            }
            false
        }
    }
}

/// One step of a pattern or a route, for [`PathPattern::can_match`]: `+`
/// and `[...x]` become one segment followed by any number of them.
#[derive(Debug, Clone)]
enum Step {
    /// One segment with this text.
    Text(String),
    /// Any one segment.
    Any,
    /// Zero or one segment.
    Maybe,
    /// Zero or more segments.
    Many,
}

impl Step {
    fn of_part(part: &Part) -> Vec<Step> {
        match part {
            Part::Literal(text) => vec![Step::Text(text.clone())],
            Part::Param { repeat, .. } => match repeat {
                Repeat::One => vec![Step::Any],
                Repeat::Optional => vec![Step::Maybe],
                Repeat::ZeroOrMore => vec![Step::Many],
                Repeat::OneOrMore => vec![Step::Any, Step::Many],
            },
        }
    }

    fn of_route(segment: &RouteSegment) -> Vec<Step> {
        match segment {
            RouteSegment::Static(name) => vec![Step::Text(name.clone())],
            RouteSegment::Dynamic => vec![Step::Any],
            RouteSegment::CatchAll => vec![Step::Any, Step::Many],
            RouteSegment::OptionalCatchAll => vec![Step::Many],
        }
    }

    fn skippable(&self) -> bool {
        matches!(self, Step::Maybe | Step::Many)
    }

    fn repeats(&self) -> bool {
        matches!(self, Step::Many)
    }

    /// Whether one segment can satisfy both steps.
    fn accepts_with(&self, other: &Step) -> bool {
        match (self, other) {
            (Step::Text(a), Step::Text(b)) => a == b,
            _ => true,
        }
    }
}

/// Percent-decodes a path segment: `None` if an escape is malformed or the
/// result isn't UTF-8.
fn decode(segment: &str) -> Option<String> {
    let bytes = segment.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}
