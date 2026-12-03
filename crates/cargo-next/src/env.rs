//! Loading the app's `.env` files into the server's environment, in Next's
//! fixed order for each mode: `.env.$mode.local`, `.env.local`, `.env.$mode`,
//! `.env`. A real environment variable beats every file.

use std::path::Path;

use anyhow::{Result, anyhow};

/// Which `.env` files a command reads.
#[derive(Debug, Clone, Copy)]
pub enum Mode {
    /// `cargo next dev`.
    Development,
    /// `cargo next start`.
    Production,
}

impl Mode {
    /// The mode's `.env` file names, highest precedence first. (`next-test`
    /// reads the test mode's, which leave out `.env.local`.)
    pub fn files(self) -> [&'static str; 4] {
        match self {
            Mode::Development => [
                ".env.development.local",
                ".env.local",
                ".env.development",
                ".env",
            ],
            Mode::Production => [
                ".env.production.local",
                ".env.local",
                ".env.production",
                ".env",
            ],
        }
    }
}

/// The variables `dir`'s `.env` files set for `mode` that the real
/// environment doesn't, to add to the server's environment, and the files
/// they came from.
pub fn load(dir: &Path, mode: Mode) -> Result<Loaded> {
    let mut loaded = Loaded::default();
    for name in mode.files() {
        let path = dir.join(name);
        let vars = match dotenvy::from_path_iter(&path) {
            Ok(vars) => vars,
            Err(e) if e.not_found() => continue,
            Err(e) => return Err(anyhow!("couldn't read {}: {e}", path.display())),
        };
        loaded.files.push(name);
        for var in vars {
            let (key, value) =
                var.map_err(|e| anyhow!("couldn't parse {}: {e}", path.display()))?;
            let taken =
                std::env::var_os(&key).is_some() || loaded.vars.iter().any(|(k, _)| *k == key);
            if !taken {
                loaded.vars.push((key, value));
            }
        }
    }
    Ok(loaded)
}

/// What [`load`] read.
#[derive(Debug, Default)]
pub struct Loaded {
    /// The variables to set, each once.
    pub vars: Vec<(String, String)>,
    /// The files that exist, highest precedence first.
    pub files: Vec<&'static str>,
}
