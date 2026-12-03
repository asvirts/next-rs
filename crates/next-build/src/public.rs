//! Reads the names of the files in `public/`, to check that no page serves
//! the same URL as one of them. Only names are read, never contents.

use std::path::{Path, PathBuf};

/// A file in `public/`.
#[derive(Debug)]
pub(crate) struct PublicFile {
    /// Its URL segments: the folder and file names under `public/`.
    pub segments: Vec<String>,
    pub path: PathBuf,
}

/// The files under `dir`, or none if there's no such folder.
pub(crate) fn scan(dir: &Path) -> Result<Vec<PublicFile>, String> {
    let mut files = Vec::new();
    if dir.is_dir() {
        walk(dir, &[], &mut files)?;
    }
    Ok(files)
}

fn walk(dir: &Path, segments: &[String], files: &mut Vec<PublicFile>) -> Result<(), String> {
    let entries =
        std::fs::read_dir(dir).map_err(|e| format!("couldn't read {}: {e}", dir.display()))?;
    for entry in entries {
        let path = entry
            .map_err(|e| format!("couldn't read {}: {e}", dir.display()))?
            .path();
        // A name that isn't UTF-8 can't be a page's URL, so it can't clash.
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let mut segments = segments.to_vec();
        segments.push(name.to_owned());
        if path.is_dir() {
            walk(&path, &segments, files)?;
        } else {
            files.push(PublicFile { segments, path });
        }
    }
    Ok(())
}
