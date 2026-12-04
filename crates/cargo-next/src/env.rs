//! Loading the app's `.env` files into the server's environment, in Next's
//! fixed order for each mode (see [`next_server::env_files`]). A real
//! environment variable beats every file, and references in the files read
//! it first.

use std::path::Path;

use anyhow::{Result, anyhow};
pub use next_server::Mode;
use next_server::env_files;

/// What [`load`] read from an app's `.env` files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loaded {
    /// The variables the files set that the real environment doesn't,
    /// expanded, to add to the server's environment.
    pub vars: Vec<(String, String)>,
    /// The files that exist, highest precedence first.
    pub files: Vec<&'static str>,
}

/// The variables `dir`'s `.env` files set for `mode` that the real
/// environment doesn't, and the files they came from.
pub fn load(dir: &Path, mode: Mode) -> Result<Loaded> {
    let loaded = env_files::load(dir, mode).map_err(|e| anyhow!(e))?;
    let mut vars = loaded.vars(|name| std::env::var(name).ok());
    vars.retain(|(key, _)| std::env::var_os(key).is_none());
    Ok(Loaded {
        vars,
        files: loaded.files,
    })
}
