//! Reads the `app/` folder into a tree of folders and `.rs` files. Only
//! names are read, never the contents of a file.

use std::path::{Path, PathBuf};

/// What a folder under `app/` means for routing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// `app/` itself.
    Root,
    /// A plain folder: one URL segment.
    Static,
    /// `(shop)`: organises files without adding to the URL.
    Group,
    /// `_lib`, or any folder inside one: compiled, never routed (#14).
    Private,
    /// A dynamic Segment, which holds a param.
    Param(ParamKind),
}

/// The kinds of dynamic Segment, each of which holds a param.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ParamKind {
    /// `[slug]`: one URL segment, any value.
    Dynamic,
    /// `[...rest]`: one or more URL segments.
    CatchAll,
    /// `[[...rest]]`: zero or more URL segments.
    OptionalCatchAll,
}

/// A folder under `app/`, with its `.rs` files and sub-folders sorted by
/// name so the generated code is stable.
#[derive(Debug)]
pub(crate) struct Folder {
    /// The folder's name on disk.
    pub name: String,
    pub path: PathBuf,
    pub kind: Kind,
    /// The `.rs` files directly inside, by file stem.
    pub files: Vec<(String, PathBuf)>,
    pub folders: Vec<Folder>,
}

impl Folder {
    /// The path of the `.rs` file named `stem` in this folder, if there is one.
    pub fn file(&self, stem: &str) -> Option<&Path> {
        self.files
            .iter()
            .find(|(s, _)| s == stem)
            .map(|(_, path)| path.as_path())
    }
}

/// Scans `app_dir`.
pub(crate) fn scan(app_dir: &Path) -> Result<Folder, String> {
    if !app_dir.is_dir() {
        return Err(format!(
            "no `app/` folder at {}; a next.rs app keeps its pages there",
            app_dir.display()
        ));
    }
    folder(app_dir, "app".to_owned(), Kind::Root)
}

fn folder(path: &Path, name: String, kind: Kind) -> Result<Folder, String> {
    let entries =
        std::fs::read_dir(path).map_err(|e| format!("couldn't read {}: {e}", path.display()))?;
    let mut entries = entries
        .map(|entry| entry.map(|e| e.path()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("couldn't read {}: {e}", path.display()))?;
    entries.sort();

    let mut files = Vec::new();
    let mut folders = Vec::new();
    for entry in entries {
        let Some(entry_name) = entry.file_name().and_then(|n| n.to_str()) else {
            return Err(format!(
                "{} isn't valid UTF-8; name files under `app/` in UTF-8",
                entry.display()
            ));
        };
        // Hidden files and folders (`.DS_Store`, editor swap files) aren't
        // part of the app.
        if entry_name.starts_with('.') {
            continue;
        }
        if entry.is_dir() {
            let child_kind = if kind == Kind::Private {
                Kind::Private
            } else {
                kind_of(entry_name)
            };
            folders.push(folder(&entry, entry_name.to_owned(), child_kind)?);
        } else if let Some(stem) = entry_name.strip_suffix(".rs") {
            files.push((stem.to_owned(), entry.clone()));
        }
    }
    Ok(Folder {
        name,
        path: path.to_owned(),
        kind,
        files,
        folders,
    })
}

fn kind_of(name: &str) -> Kind {
    if name.starts_with('(') && name.ends_with(')') {
        Kind::Group
    } else if name.starts_with('_') {
        Kind::Private
    } else if name.starts_with("[[...") && name.ends_with("]]") {
        Kind::Param(ParamKind::OptionalCatchAll)
    } else if name.starts_with("[...") && name.ends_with(']') {
        Kind::Param(ParamKind::CatchAll)
    } else if name.starts_with('[') && name.ends_with(']') {
        Kind::Param(ParamKind::Dynamic)
    } else {
        Kind::Static
    }
}
