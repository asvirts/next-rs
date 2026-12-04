//! Build-time code generation for next.rs apps.
//!
//! An app's build.rs calls [`routes`], which scans `app/` and writes the
//! generated routes file that `next::app!()` includes (ADR-0004). It reads
//! only folder and file names under `app/`, never the contents of a file
//! there. Beside `app/`, it reads the App config in `next.toml` (ADR-0017)
//! and the `MATCHER` of `middleware.rs`, with a `syn` scan of that one item
//! (ADR-0004's amendment), and notes whether there's an `instrumentation.rs`.

#![warn(missing_docs)]

mod codegen;
mod middleware;
mod names;
mod public;
mod scan;
mod unsupported;

use std::path::{Path, PathBuf};

/// Scans the app's `app/` folder and writes its generated routes into
/// `OUT_DIR`. It also reads the names of the files in `public/`, since a page
/// and a `public/` file can't serve the same URL, and `next.toml`, whose
/// values it compiles in. Call it from the app's build.rs:
///
/// ```ignore
/// fn main() {
///     next_build::routes();
/// }
/// ```
///
/// A routing mistake stops the build with a message naming the files
/// involved, and a mistake in `next.toml` with its line and column, as
/// `cargo next` reports it.
pub fn routes() {
    let manifest_dir = PathBuf::from(env("CARGO_MANIFEST_DIR"));
    let out_dir = PathBuf::from(env("OUT_DIR"));

    println!("cargo::rerun-if-changed=app");
    // Only when it exists: cargo reruns a build script on every build while a
    // path it watches is missing, which would recompile the app every time.
    // So a `public/` created later is checked from the next change to `app/`,
    // and so are a `middleware.rs` and an `instrumentation.rs`.
    // `cargo next` makes that change when it sees a new one: it dates `app/`
    // from then.
    if manifest_dir.join("public").is_dir() {
        println!("cargo::rerun-if-changed=public");
    }
    // Only when it exists, for the same reason. A `next.toml` created later
    // is read from the next change to `app/`, as `public/` is.
    if manifest_dir.join(next_config::FILE_NAME).is_file() {
        println!("cargo::rerun-if-changed={}", next_config::FILE_NAME);
    }
    // Only when it exists, for the same reason: its `MATCHER` is compiled in.
    if manifest_dir.join(middleware::FILE_NAME).is_file() {
        println!("cargo::rerun-if-changed={}", middleware::FILE_NAME);
    }
    // Only when it exists, for the same reason: deleting it drops its hooks.
    if manifest_dir.join(INSTRUMENTATION).is_file() {
        println!("cargo::rerun-if-changed={INSTRUMENTATION}");
    }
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

/// The file beside `app/` whose `init` and `on_request_error` the app's
/// entry point calls.
const INSTRUMENTATION: &str = "instrumentation.rs";

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| {
        fail(&format!(
            "{name} is not set; call next_build::routes() from build.rs"
        ))
    })
}

/// Prints each line of `message` as an error and stops the build.
fn fail(message: &str) -> ! {
    for line in message.lines() {
        eprintln!("error: {line}");
    }
    std::process::exit(1);
}

/// Generates the routes file for the `app/` folder at `app_dir`, checking
/// its pages against the files in the `public/` folder beside it, with the
/// App config in the `next.toml` beside it compiled in, and the
/// `middleware.rs` and `instrumentation.rs` beside it, if there are any,
/// checked and called.
pub fn generate(app_dir: &Path) -> Result<String, String> {
    let app_root = app_dir.parent().unwrap_or(app_dir);
    // Read first, as `cargo next` reads it, so a typo is reported the same
    // way whichever reads it.
    let config = next_config::load(app_root).map_err(|e| e.to_string())?;
    let public_dir = app_dir.with_file_name("public");
    let root = scan::scan(app_dir)?;
    unsupported::check(&root)?;
    let middleware = middleware::scan(app_root)?;
    let instrumentation = Some(app_root.join(INSTRUMENTATION)).filter(|path| path.is_file());
    codegen::generate(
        &root,
        &public::scan(&public_dir)?,
        &config,
        middleware.as_ref(),
        instrumentation.as_deref(),
    )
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
    fn sibling_catch_alls_must_agree() {
        let dir = app(&["layout.rs", "docs/[...a]/page.rs", "docs/[...b]/page.rs"]);
        let err = generate(&dir.path().join("app")).unwrap_err();
        assert!(err.contains("`[...a]` and `[...b]`"), "{err}");

        let dir = app(&["layout.rs", "(x)/[...a]/page.rs", "(y)/[[...b]]/page.rs"]);
        let err = generate(&dir.path().join("app")).unwrap_err();
        assert!(err.contains("an optional catch-all (`[[...b]]`)"), "{err}");
    }

    #[test]
    fn sibling_dynamic_folders_that_agree_are_fine() {
        let dir = app(&[
            "layout.rs",
            "[id]/page.rs",
            "[id]/edit/page.rs",
            "(admin)/[id]/settings/page.rs",
            "[id]/[...rest]/page.rs",
            "[[...all]]/page.rs",
            "[[...all]]/_lib/page.rs",
        ]);
        let err = generate(&dir.path().join("app"));
        assert!(err.is_ok(), "{err:?}");
    }

    #[test]
    fn a_page_below_a_catch_all_is_an_error() {
        let dir = app(&["layout.rs", "[...rest]/edit/page.rs"]);
        let err = generate(&dir.path().join("app")).unwrap_err();
        assert!(err.contains("below a catch-all Segment"), "{err}");
    }

    #[test]
    fn unsupported_route_files_and_folders_are_all_reported() {
        let dir = app(&[
            "layout.rs",
            "@modal/page.rs",
            "(.)photo/page.rs",
            "blog/template.rs",
        ]);
        let err = generate(&dir.path().join("app")).unwrap_err();
        assert_eq!(err.lines().count(), 3, "{err}");
        assert!(err.contains("parallel routes"), "{err}");
        assert!(err.contains("intercepting routes"), "{err}");
        assert!(
            err.contains("`template.rs` (templates) is not supported yet"),
            "{err}"
        );
    }

    #[test]
    fn private_folders_may_hold_any_name() {
        let dir = app(&["layout.rs", "_lib/@x/route.rs", "_lib/(.)y/error.rs"]);
        let err = generate(&dir.path().join("app"));
        assert!(err.is_ok(), "{err:?}");
    }

    #[test]
    fn a_route_handler_needs_no_root_layout() {
        let dir = app(&["api/route.rs", "(v1)/feed/route.rs"]);
        let err = generate(&dir.path().join("app"));
        assert!(err.is_ok(), "{err:?}");
    }

    #[test]
    fn a_route_handler_below_a_catch_all_is_an_error() {
        let dir = app(&["layout.rs", "[...rest]/feed/route.rs"]);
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

    #[test]
    fn a_loading_state_with_no_root_layout_at_or_above_it_is_an_error() {
        let dir = app(&["(site)/layout.rs", "(site)/page.rs", "loading.rs"]);
        let err = generate(&dir.path().join("app")).unwrap_err();
        assert!(err.contains("missing root layout"), "{err}");
        assert!(err.contains("loading.rs"), "{err}");

        // In the Segment of the root layout, it renders inside that layout.
        let dir = app(&["layout.rs", "loading.rs", "blog/loading.rs"]);
        let err = generate(&dir.path().join("app"));
        assert!(err.is_ok(), "{err:?}");
    }

    #[test]
    fn an_error_page_with_no_root_layout_at_or_above_it_is_an_error() {
        let dir = app(&["(site)/layout.rs", "(site)/page.rs", "error.rs"]);
        let err = generate(&dir.path().join("app")).unwrap_err();
        assert!(err.contains("missing root layout"), "{err}");
        assert!(err.contains("error.rs"), "{err}");

        // In the Segment of the root layout, it renders inside that layout.
        let dir = app(&["layout.rs", "error.rs", "blog/error.rs", "blog/page.rs"]);
        let err = generate(&dir.path().join("app"));
        assert!(err.is_ok(), "{err:?}");
    }

    #[test]
    fn a_not_found_page_with_no_root_layout_at_or_above_it_is_an_error() {
        let dir = app(&["(site)/layout.rs", "(site)/page.rs", "not_found.rs"]);
        let err = generate(&dir.path().join("app")).unwrap_err();
        assert!(err.contains("missing root layout"), "{err}");
        assert!(err.contains("not_found.rs"), "{err}");
        assert!(err.contains("every not-found page needs"), "{err}");

        // In the Segment of the root layout, or in its Route group, it
        // renders inside that layout.
        let dir = app(&[
            "layout.rs",
            "not_found.rs",
            "blog/not_found.rs",
            "blog/page.rs",
        ]);
        let err = generate(&dir.path().join("app"));
        assert!(err.is_ok(), "{err:?}");
        let dir = app(&["(site)/layout.rs", "(site)/not_found.rs", "(site)/page.rs"]);
        let err = generate(&dir.path().join("app"));
        assert!(err.is_ok(), "{err:?}");
    }

    #[test]
    fn forbidden_and_unauthorized_pages_with_no_root_layout_at_or_above_them_are_errors() {
        for (file, what) in [
            ("forbidden.rs", "every forbidden page needs"),
            ("unauthorized.rs", "every unauthorized page needs"),
        ] {
            let dir = app(&["(site)/layout.rs", "(site)/page.rs", file]);
            let err = generate(&dir.path().join("app")).unwrap_err();
            assert!(err.contains("missing root layout"), "{err}");
            assert!(err.contains(file), "{err}");
            assert!(err.contains(what), "{err}");

            let nested = format!("blog/{file}");
            let dir = app(&["layout.rs", file, &nested, "blog/page.rs"]);
            let err = generate(&dir.path().join("app"));
            assert!(err.is_ok(), "{err:?}");
        }
    }

    #[test]
    fn a_global_error_page_belongs_only_at_the_root_of_app() {
        for folder in ["blog", "(site)"] {
            let misplaced = format!("{folder}/global_error.rs");
            let dir = app(&["layout.rs", "page.rs", &misplaced]);
            let err = generate(&dir.path().join("app")).unwrap_err();
            assert!(err.contains(folder), "{err}");
            assert!(
                err.contains("global_error.rs isn't at the root of `app/`"),
                "{err}"
            );
            assert!(
                err.contains("belongs only at `app/global_error.rs`"),
                "{err}"
            );
        }

        // It replaces the root layout, so it needs none above it.
        let dir = app(&["(site)/layout.rs", "(site)/page.rs", "global_error.rs"]);
        let err = generate(&dir.path().join("app"));
        assert!(err.is_ok(), "{err:?}");

        // A private folder isn't routed, so its files are plain modules.
        let dir = app(&["layout.rs", "_lib/global_error.rs"]);
        let err = generate(&dir.path().join("app"));
        assert!(err.is_ok(), "{err:?}");
    }

    #[test]
    fn a_page_and_a_public_file_at_one_url_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("app/docs/intro")).unwrap();
        std::fs::write(root.join("app/layout.rs"), "").unwrap();
        std::fs::write(root.join("app/docs/intro/page.rs"), "").unwrap();
        std::fs::create_dir_all(root.join("public/docs")).unwrap();
        std::fs::write(root.join("public/docs/intro"), "").unwrap();
        std::fs::write(root.join("public/docs/other.txt"), "").unwrap();

        let err = generate(&root.join("app")).unwrap_err();
        assert!(err.contains("both serve `/docs/intro`"), "{err}");
        assert!(
            err.contains(&format!("{}", root.join("public/docs/intro").display())),
            "{err}"
        );

        std::fs::remove_file(root.join("public/docs/intro")).unwrap();
        assert!(generate(&root.join("app")).is_ok());
    }

    #[test]
    fn a_mistake_in_next_toml_is_reported_with_its_place() {
        let dir = app(&["layout.rs", "page.rs"]);
        std::fs::write(dir.path().join("next.toml"), "\ntrailing_slashes = true\n").unwrap();
        let err = generate(&dir.path().join("app")).unwrap_err();
        assert_eq!(
            err,
            "next.toml:2:1: unknown key `trailing_slashes`; did you mean `trailing_slash`?"
        );
    }
}
