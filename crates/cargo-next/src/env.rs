//! Loading the app's `.env` files into the server's environment, in Next's
//! fixed order for each mode (see [`next_server::env_files`]). A real
//! environment variable beats every file.

use std::path::Path;

use anyhow::{Result, anyhow};
pub use next_server::Mode;
use next_server::env_files::{self, EnvFiles};

/// The variables `dir`'s `.env` files set for `mode` that the real
/// environment doesn't, to add to the server's environment, and the files
/// they came from.
pub fn load(dir: &Path, mode: Mode) -> Result<EnvFiles> {
    let mut loaded = env_files::load(dir, mode).map_err(|e| anyhow!(e))?;
    loaded
        .vars
        .retain(|(key, _)| std::env::var_os(key).is_none());
    Ok(loaded)
}
