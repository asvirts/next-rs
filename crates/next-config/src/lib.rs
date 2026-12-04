//! The App config of a next.rs app: `next.toml`, beside its `Cargo.toml`
//! (ADR-0017).
//!
//! One parser for every reader: `cargo next` reads the file before it
//! compiles anything, and the app's build.rs reads it again and compiles the
//! values in. Nothing reads it at runtime. A missing file means every
//! default. An unknown key, a wrong type or a bad value is a [`Diagnostic`]
//! with the file, line and column, and an unknown key gets a did-you-mean.
//!
//! It also holds the path-pattern syntax that middleware's `MATCHER` and the
//! URL rules share, with the one matcher the build and the server both use.
//!
//! This crate depends only on `serde` and `toml`, so it builds for wasm32.

#![warn(missing_docs)]

mod diagnostic;
mod pattern;
mod schema;

use std::path::Path;

pub use diagnostic::{Diagnostic, closest};
pub use pattern::{Capture, Captures, PathPattern, PatternError, RouteSegment};
pub use schema::{
    Adapter, AdapterConfig, CacheLife, Config, Css, Dev, HeaderRule, Hyper, RedirectRule,
    RewriteRule, StaleTimes, UnknownAdapter, Vercel,
};

/// The App config's file name, in the app's folder beside `Cargo.toml`.
pub const FILE_NAME: &str = "next.toml";

/// Parses `source`, the text of a `next.toml`.
pub fn parse(source: &str) -> Result<Config, Diagnostic> {
    toml::from_str(source).map_err(|e| Diagnostic::from_toml(FILE_NAME, source, &e))
}

/// Reads and parses the `next.toml` in `dir`, the app's folder. Without one,
/// every option takes its default, as an app without `next.config` does in
/// Next.
pub fn load(dir: &Path) -> Result<Config, Diagnostic> {
    match std::fs::read_to_string(dir.join(FILE_NAME)) {
        Ok(source) => parse(&source),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
        Err(e) => Err(Diagnostic::unreadable(FILE_NAME, &e)),
    }
}
