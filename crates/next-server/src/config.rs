//! The App config values the server and the app's `Route` need.

/// What `next.toml` says that the server and the generated `Route` act on.
/// build.rs reads next.toml and compiles these values into the generated
/// routes file, so nothing reads the file at runtime (ADR-0017).
///
/// It grows with each option that gets its behaviour; next-build, which
/// writes every field, is released in step with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppConfig {
    /// `next.toml`'s `trailing_slash`: whether pages are served at paths
    /// that end in `/`.
    pub trailing_slash: bool,
    /// `next.toml`'s `base_path`, such as `/docs`: the path the whole app
    /// is served under, which every `Route` is written with. Empty to serve
    /// the app at `/`.
    pub base_path: &'static str,
}

impl AppConfig {
    /// Every option's default, as with no `next.toml`.
    pub const DEFAULT: Self = Self {
        trailing_slash: false,
        base_path: "",
    };
}

impl AppConfig {
    /// The part of the encoded request `path` below `base_path`, such as
    /// `/about` for `/docs/about`; `/` for `/docs` and `/docs/`. `None` for a
    /// path outside it, such as `/about` or `/docsabout`.
    pub(crate) fn below_base_path<'a>(&self, path: &'a str) -> Option<&'a str> {
        match path.strip_prefix(self.base_path)? {
            "" => Some("/"),
            rest if rest.starts_with('/') => Some(rest),
            _ => None,
        }
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self::DEFAULT
    }
}
