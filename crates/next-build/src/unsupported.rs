//! Route files and folders that Next.js has and next.rs doesn't yet. They
//! fail the build rather than being compiled as plain modules, so a file an
//! app developer wrote is never silently ignored. Each later milestone
//! deletes its own rejection.

use std::path::Path;

use crate::scan::{Folder, Kind};

/// Route files of later milestones, by file stem, with what they're for.
const LATER_ROUTE_FILES: &[(&str, &str)] = &[
    ("loading", "loading states"),
    ("error", "Error boundaries"),
    ("global_error", "the root Error boundary"),
    ("not_found", "not-found boundaries"),
    ("template", "templates"),
    ("default", "parallel route fallbacks"),
    ("forbidden", "forbidden pages"),
    ("unauthorized", "unauthorized pages"),
    ("route", "Route handlers"),
];

/// Files beside `app/` that later milestones read, with what they're for.
const LATER_FILES_BESIDE_APP: &[(&str, &str)] = &[
    ("middleware.rs", "middleware"),
    ("instrumentation.rs", "instrumentation"),
];

/// Checks the `app/` tree at `root`, and the folder it sits in, for Route
/// files and folders next.rs doesn't support. Every one found is reported,
/// one per line.
pub(crate) fn check(root: &Folder) -> Result<(), String> {
    let mut errors = Vec::new();
    if let Some(beside) = root.path.parent() {
        for (file, what) in LATER_FILES_BESIDE_APP {
            let path = beside.join(file);
            if path.is_file() {
                errors.push(not_supported_yet(&path, file, what));
            }
        }
    }
    check_folder(root, &mut errors);
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

fn check_folder(folder: &Folder, errors: &mut Vec<String>) {
    // A private folder isn't routed, so its files are plain modules.
    if folder.kind == Kind::Private {
        return;
    }
    if folder.name.starts_with('@') {
        errors.push(format!(
            "{}: parallel routes (`@slot` folders) are not supported in v0.1; rename the \
             folder, or start its name with `_` to keep it out of routing",
            folder.path.display()
        ));
    } else if ["(.)", "(..)", "(...)"]
        .iter()
        .any(|marker| folder.name.starts_with(marker))
    {
        errors.push(format!(
            "{}: intercepting routes (`(.)x`, `(..)x` and `(...)x` folders) are not supported \
             in v0.1; rename the folder, or start its name with `_` to keep it out of routing",
            folder.path.display()
        ));
    }
    for (stem, path) in &folder.files {
        if let Some((_, what)) = LATER_ROUTE_FILES.iter().find(|(s, _)| s == stem) {
            errors.push(not_supported_yet(path, &format!("{stem}.rs"), what));
        }
    }
    for child in &folder.folders {
        check_folder(child, errors);
    }
}

fn not_supported_yet(path: &Path, file: &str, what: &str) -> String {
    format!(
        "{}: `{file}` ({what}) is not supported yet; remove or rename it",
        path.display()
    )
}
