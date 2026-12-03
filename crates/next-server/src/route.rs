//! What the generated `Route` enum builds on: request targets and path
//! decoding.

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
    use super::segments;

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
