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
}

impl AppConfig {
    /// Every option's default, as with no `next.toml`.
    pub const DEFAULT: Self = Self {
        trailing_slash: false,
    };
}

impl Default for AppConfig {
    fn default() -> Self {
        Self::DEFAULT
    }
}
