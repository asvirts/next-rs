//! Build-time code generation for next.rs apps.
//!
//! An app's build.rs calls [`routes`], which scans `app/` and writes the
//! generated routes file that `next::app!()` includes (ADR-0004). It reads
//! only folder and file names, never the contents of a file.

#![warn(missing_docs)]

mod codegen;
mod names;
mod scan;

use std::path::{Path, PathBuf};

/// Scans the app's `app/` folder and writes its generated routes into
/// `OUT_DIR`. Call it from the app's build.rs:
///
/// ```ignore
/// fn main() {
///     next_build::routes();
/// }
/// ```
///
/// A routing mistake stops the build with a message naming the files involved.
pub fn routes() {
    let manifest_dir = PathBuf::from(env("CARGO_MANIFEST_DIR"));
    let out_dir = PathBuf::from(env("OUT_DIR"));

    println!("cargo::rerun-if-changed=app");
    println!("cargo::rustc-check-cfg=cfg(next_islands)");

    match generate(&manifest_dir.join("app")) {
        Ok(code) => {
            let path = out_dir.join("next_routes.rs");
            if let Err(e) = std::fs::write(&path, code) {
                fail(&format!("couldn't write {}: {e}", path.display()));
            }
        }
        Err(e) => fail(&e),
    }
}

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| {
        fail(&format!(
            "{name} is not set; call next_build::routes() from build.rs"
        ))
    })
}

fn fail(message: &str) -> ! {
    eprintln!("error: {message}");
    std::process::exit(1);
}

/// Generates the routes file for the `app/` folder at `app_dir`.
pub fn generate(app_dir: &Path) -> Result<String, String> {
    codegen::generate(&scan::scan(app_dir)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(files: &[&str]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for file in files {
            let path = dir.path().join("app").join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        }
        dir
    }

    #[test]
    fn a_repeated_param_name_is_an_error() {
        let dir = app(&["layout.rs", "[id]/x/[id]/page.rs"]);
        let err = generate(&dir.path().join("app")).unwrap_err();
        assert!(err.contains("repeats the param `id`"), "{err}");
    }

    #[test]
    fn a_page_below_a_catch_all_is_an_error() {
        let dir = app(&["layout.rs", "[...rest]/edit/page.rs"]);
        let err = generate(&dir.path().join("app")).unwrap_err();
        assert!(err.contains("below a catch-all Segment"), "{err}");
    }

    #[test]
    fn missing_root_layout_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("app")).unwrap();
        std::fs::write(dir.path().join("app/page.rs"), "").unwrap();
        let err = generate(&dir.path().join("app")).unwrap_err();
        assert!(err.contains("missing root layout"), "{err}");
    }
}
