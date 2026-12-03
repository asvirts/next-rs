//! What the generated `Route` enum builds on: request targets, path
//! encoding and decoding, and [`Href`].

use std::fmt::{self, Display, Write as _};

/// Something a request can be sent to: a path such as `"/about"`, or a
/// value of the app's generated `Route` enum.
pub trait IntoPath {
    /// The encoded path, starting with `/`.
    fn into_path(self) -> String;
}

impl IntoPath for &str {
    fn into_path(self) -> String {
        self.to_owned()
    }
}

impl IntoPath for String {
    fn into_path(self) -> String {
        self
    }
}

impl IntoPath for &String {
    fn into_path(self) -> String {
        self.clone()
    }
}

/// A Route with a query string or a fragment, such as `/search?q=rust#top`.
///
/// Only a `Route` builds one, with `.query(..)` or `.hash(..)`, so an `Href`
/// always points at a page that exists. `Display` gives the encoded URL.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Href {
    path: String,
    query: String,
    hash: Option<String>,
}

impl Href {
    /// Adds `pairs` to the query string, in order, after any it already has.
    /// Keys and values are encoded as a form would encode them, as Next's
    /// `query` object is.
    pub fn query<K: Display, V: Display>(
        mut self,
        pairs: impl IntoIterator<Item = (K, V)>,
    ) -> Self {
        for (key, value) in pairs {
            if !self.query.is_empty() {
                self.query.push('&');
            }
            form_encode(&mut self.query, &key.to_string());
            self.query.push('=');
            form_encode(&mut self.query, &value.to_string());
        }
        self
    }

    /// Sets the fragment, replacing any it already has. A leading `#` is
    /// optional, and an empty fragment removes it.
    pub fn hash(mut self, fragment: impl AsRef<str>) -> Self {
        let fragment = fragment.as_ref();
        let fragment = fragment.strip_prefix('#').unwrap_or(fragment);
        self.hash = (!fragment.is_empty()).then(|| {
            let mut encoded = String::new();
            encode(&mut encoded, fragment, b"/?");
            encoded
        });
        self
    }
}

impl Display for Href {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.path)?;
        if !self.query.is_empty() {
            f.write_char('?')?;
            f.write_str(&self.query)?;
        }
        if let Some(hash) = &self.hash {
            f.write_char('#')?;
            f.write_str(hash)?;
        }
        Ok(())
    }
}

/// What a link or a redirect can point at: a `Route`, or an [`Href`] from a
/// Route's `.query(..)` or `.hash(..)`. Never a raw path, so a link to a page
/// that doesn't exist is a compile error. The generated `Route` implements
/// it.
#[diagnostic::on_unimplemented(
    message = "expected a `Route` or an `Href`, not `{Self}`",
    label = "not a `Route`",
    note = "point at a page with its `Route` variant, such as `href: Route::About`, so a link \
            or redirect can't target a page that doesn't exist",
    note = "add a query or fragment with `Route::Search.query(..)` or `.hash(..)`; for an \
            external link, write `a {{ href: .. }}`"
)]
pub trait IntoHref {
    /// The `Href` to point at.
    fn into_href(self) -> Href;
}

impl IntoHref for Href {
    fn into_href(self) -> Href {
        self
    }
}

impl IntoHref for &Href {
    fn into_href(self) -> Href {
        self.clone()
    }
}

impl IntoPath for Href {
    fn into_path(self) -> String {
        self.to_string()
    }
}

impl IntoPath for &Href {
    fn into_path(self) -> String {
        self.to_string()
    }
}

/// The [`Href`] for a Route, which the generated `.query(..)` and `.hash(..)`
/// start from.
pub fn href(route: &impl Display) -> Href {
    Href {
        path: route.to_string(),
        query: String::new(),
        hash: None,
    }
}

/// Writes the encoded path of a page whose URL segments are `segments`, as
/// the generated `Route`'s `Display` does: `/` and then each segment,
/// percent-encoded, with `/` between them.
pub fn write_path<'a>(
    f: &mut fmt::Formatter<'_>,
    segments: impl IntoIterator<Item = &'a str>,
) -> fmt::Result {
    let mut path = String::new();
    for segment in segments {
        path.push('/');
        encode(&mut path, segment, b"");
    }
    if path.is_empty() {
        path.push('/');
    }
    f.write_str(&path)
}

/// Percent-encodes every byte of `s` that isn't an RFC 3986 `pchar` (less
/// `%`) or in `also`.
fn encode(out: &mut String, s: &str, also: &[u8]) {
    for byte in s.bytes() {
        if byte.is_ascii_alphanumeric()
            || b"-._~!$&'()*+,;=:@".contains(&byte)
            || also.contains(&byte)
        {
            out.push(byte as char);
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
}

/// Encodes `s` as `application/x-www-form-urlencoded` does, as the browser's
/// `URLSearchParams` writes a query string.
fn form_encode(out: &mut String, s: &str) {
    for byte in s.bytes() {
        if byte.is_ascii_alphanumeric() || b"*-._".contains(&byte) {
            out.push(byte as char);
        } else if byte == b' ' {
            out.push('+');
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
}

/// Splits an encoded path into its percent-decoded segments, so the
/// generated `Route::parse` can match them. `None` if the path doesn't start
/// with `/`, has an empty segment (`//` or a trailing `/`), or doesn't
/// decode to UTF-8. `/` has no segments.
pub fn segments(path: &str) -> Option<Vec<String>> {
    let rest = path.strip_prefix('/')?;
    if rest.is_empty() {
        return Some(Vec::new());
    }
    rest.split('/')
        .map(|segment| {
            if segment.is_empty() {
                None
            } else {
                percent_decode(segment)
            }
        })
        .collect()
}

fn percent_decode(segment: &str) -> Option<String> {
    let bytes = segment.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = bytes.get(i + 1..i + 3)?;
            if !hex.iter().all(u8::is_ascii_hexdigit) {
                return None;
            }
            let hex = std::str::from_utf8(hex).expect("hex digits are ASCII");
            out.push(u8::from_str_radix(hex, 16).expect("two hex digits fit a byte"));
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::{segments, write_path};

    struct Path(&'static [&'static str]);

    impl std::fmt::Display for Path {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write_path(f, self.0.iter().copied())
        }
    }

    #[test]
    fn writes_encoded_paths() {
        assert_eq!(Path(&[]).to_string(), "/");
        assert_eq!(
            Path(&["docs", "getting-started"]).to_string(),
            "/docs/getting-started"
        );
        assert_eq!(Path(&["café"]).to_string(), "/caf%C3%A9");
        assert_eq!(Path(&["a b%/?#"]).to_string(), "/a%20b%25%2F%3F%23");
    }

    #[test]
    fn splits_and_decodes_segments() {
        assert_eq!(segments("/"), Some(vec![]));
        assert_eq!(
            segments("/docs/getting-started"),
            Some(vec!["docs".to_owned(), "getting-started".to_owned()])
        );
        assert_eq!(segments("/caf%C3%A9"), Some(vec!["café".to_owned()]));
        assert_eq!(segments("/caf%c3%a9"), Some(vec!["café".to_owned()]));
    }

    #[test]
    fn rejects_paths_no_page_can_match() {
        assert_eq!(segments(""), None);
        assert_eq!(segments("about"), None);
        assert_eq!(segments("/about/"), None);
        assert_eq!(segments("/a//b"), None);
        assert_eq!(segments("/%zz"), None);
        assert_eq!(segments("/%E9"), None);
        assert_eq!(segments("/%4"), None);
        assert_eq!(segments("/%+1"), None);
    }
}
