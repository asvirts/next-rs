//! `cargo next build`: build the production server for the hyper Adapter
//! and write it, with its static files, to the hyper output folder.

use std::fs::File;
use std::path::Path;
use std::time::SystemTime;

use anyhow::{Context as _, Result};

use crate::project::{Entry, Project};

pub fn run() -> Result<()> {
    build(&Project::discover()?)
}

/// Builds `project`'s production server in release and writes the hyper
/// output folder: the server binary with a `static/` folder (a copy of
/// `public/`) beside it.
pub fn build(project: &Project) -> Result<()> {
    eprintln!("   Creating an optimized production build...");
    // Sources saved while the build runs must leave the output stale, so the
    // output is dated from when the build started.
    let started = SystemTime::now();
    let entry = project.write_entry(Entry::HyperProd)?;
    let exe = project.build(Entry::HyperProd, &entry)?;

    let out = project.hyper_output_dir();
    if out.exists() {
        std::fs::remove_dir_all(&out)
            .with_context(|| format!("couldn't clear {}", out.display()))?;
    }
    std::fs::create_dir_all(&out).with_context(|| format!("couldn't create {}", out.display()))?;
    let public = project.dir.join("public");
    let statics = out.join("static");
    if public.is_dir() {
        copy_dir(&public, &statics)?;
    } else {
        std::fs::create_dir(&statics)
            .with_context(|| format!("couldn't create {}", statics.display()))?;
    }
    // The server goes in last: `start` treats a missing server as no build.
    let server = project.hyper_server();
    std::fs::copy(&exe, &server)
        .with_context(|| format!("couldn't copy {} to {}", exe.display(), server.display()))?;
    File::options()
        .write(true)
        .open(&server)
        .and_then(|f| f.set_modified(started))
        .with_context(|| format!("couldn't date {}", server.display()))?;

    eprintln!("   ✓ Built {}", out.display());
    Ok(())
}

fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to).with_context(|| format!("couldn't create {}", to.display()))?;
    for entry in
        std::fs::read_dir(from).with_context(|| format!("couldn't read {}", from.display()))?
    {
        let entry = entry?;
        let (src, dst) = (entry.path(), to.join(entry.file_name()));
        if src.is_dir() {
            copy_dir(&src, &dst)?;
        } else {
            std::fs::copy(&src, &dst)
                .with_context(|| format!("couldn't copy {} to {}", src.display(), dst.display()))?;
        }
    }
    Ok(())
}
