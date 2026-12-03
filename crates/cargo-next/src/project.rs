//! The app crate `cargo next` runs in, its generated entry crates, and
//! building them.

use std::io::{BufRead as _, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context as _, Result, anyhow, bail};
use serde::Deserialize;
use tokio::io::AsyncBufReadExt as _;

/// The app crate in the current folder.
pub struct Project {
    /// The package name.
    pub name: String,
    /// The package name plus a hash of its folder. It names the app's entry
    /// crates and server binaries, which must not clash when several apps
    /// share a target folder: every binary lands in the same profile folder.
    id: String,
    /// The folder holding the app's Cargo.toml.
    pub dir: PathBuf,
    /// The Cargo target folder the app builds into.
    pub target_dir: PathBuf,
    /// The app's Cargo.lock, if it has one.
    lockfile: PathBuf,
    /// How the app depends on `next`, which decides how the entry crate
    /// depends on the Adapter crate.
    next_dep: NextDep,
}

enum NextDep {
    Path(PathBuf),
    Version(String),
}

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
    workspace_root: PathBuf,
    target_directory: PathBuf,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    manifest_path: PathBuf,
    dependencies: Vec<Dependency>,
}

#[derive(Deserialize)]
struct Dependency {
    name: String,
    req: String,
    kind: Option<String>,
    path: Option<PathBuf>,
}

/// The kind of entry crate to generate.
#[derive(Clone, Copy)]
pub enum Entry {
    /// The hyper server `cargo next dev` runs.
    HyperDev,
}

impl Entry {
    fn dir_name(self) -> &'static str {
        match self {
            Entry::HyperDev => "entry-hyper-dev",
        }
    }

    fn bin_suffix(self) -> &'static str {
        match self {
            Entry::HyperDev => "dev",
        }
    }

    fn mode(self) -> &'static str {
        match self {
            Entry::HyperDev => "Development",
        }
    }
}

pub fn cargo() -> Command {
    Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
}

impl Project {
    /// Finds the app crate in the current folder.
    pub fn discover() -> Result<Self> {
        let cwd = std::env::current_dir()?;
        // Without --no-deps, cargo resolves the graph and writes Cargo.lock if
        // it's missing, so the entry crate has a lockfile to copy.
        let output = cargo()
            .args(["metadata", "--format-version", "1"])
            .current_dir(&cwd)
            .stderr(Stdio::inherit())
            .output()
            .context("couldn't run `cargo metadata`")?;
        if !output.status.success() {
            bail!(
                "`cargo metadata` failed; is {} a Cargo package?",
                cwd.display()
            );
        }
        let meta: Metadata =
            serde_json::from_slice(&output.stdout).context("unexpected `cargo metadata` output")?;

        let manifest = cwd.join("Cargo.toml").canonicalize().map_err(|_| {
            anyhow!(
                "no Cargo.toml in {}; run `cargo next` in a next.rs app's folder",
                cwd.display()
            )
        })?;
        let package = meta
            .packages
            .into_iter()
            .find(|p| p.manifest_path.canonicalize().is_ok_and(|m| m == manifest))
            .ok_or_else(|| {
                anyhow!(
                    "{} isn't a package; run `cargo next` in a next.rs app's folder",
                    cwd.display()
                )
            })?;
        let next = package
            .dependencies
            .iter()
            .find(|d| d.name == "next" && d.kind.is_none())
            .ok_or_else(|| {
                anyhow!(
                    "`{}` doesn't depend on `next`, so it isn't a next.rs app",
                    package.name
                )
            })?;
        let next_dep = match &next.path {
            Some(path) => NextDep::Path(path.clone()),
            None => NextDep::Version(next.req.clone()),
        };
        let dir = manifest
            .parent()
            .expect("a manifest has a parent")
            .to_owned();
        Ok(Self {
            id: format!(
                "{}-{:08x}",
                package.name,
                fnv1a(dir.to_string_lossy().as_bytes())
            ),
            dir,
            name: package.name,
            target_dir: meta.target_directory,
            lockfile: meta.workspace_root.join("Cargo.lock"),
            next_dep,
        })
    }

    /// The name of the server binary `entry` builds.
    pub fn bin_name(&self, entry: Entry) -> String {
        format!("{}-{}", self.id, entry.bin_suffix())
    }

    /// Writes the entry crate for `entry` under `target/next/<app id>/` and
    /// returns its folder. Files are only rewritten when they change, so an unchanged
    /// entry crate never triggers a rebuild.
    pub fn write_entry(&self, entry: Entry) -> Result<PathBuf> {
        let dir = self
            .target_dir
            .join("next")
            .join(&self.id)
            .join(entry.dir_name());
        std::fs::create_dir_all(&dir)?;

        let adapter = match &self.next_dep {
            NextDep::Path(next) => {
                let path = next
                    .parent()
                    .map(|p| p.join("next-hyper"))
                    .unwrap_or_default();
                format!("{{ path = {} }}", toml_str(&path.to_string_lossy()))
            }
            NextDep::Version(req) => toml_str(req),
        };
        let manifest = format!(
            "# Generated by cargo next. Do not edit.\n\
             [package]\nname = \"next-{dir_name}\"\nversion = \"0.0.0\"\nedition = \"2024\"\npublish = false\n\n\
             [[bin]]\nname = \"{bin}\"\npath = \"main.rs\"\n\n\
             [dependencies]\napp = {{ package = {name}, path = {app} }}\nnext-hyper = {adapter}\n\n\
             [workspace]\n",
            dir_name = entry.dir_name(),
            bin = self.bin_name(entry),
            name = toml_str(&self.name),
            app = toml_str(&self.dir.to_string_lossy()),
        );
        let main = format!(
            "// Generated by cargo next. Do not edit.\n\n\
             fn main() {{\n    next_hyper::run(app::__next_app(), next_hyper::Mode::{})\n}}\n",
            entry.mode()
        );
        write_if_changed(&dir.join("Cargo.toml"), &manifest)?;
        write_if_changed(&dir.join("main.rs"), &main)?;

        // Copy the app's lockfile so the entry crate builds the same versions.
        // Cargo then adds the entry's own packages to the copy, so only copy
        // again when the app's lockfile itself has changed.
        if let Ok(lock) = std::fs::read_to_string(&self.lockfile) {
            let seen = dir.join("app.lock");
            if std::fs::read_to_string(&seen).ok().as_deref() != Some(lock.as_str()) {
                std::fs::write(dir.join("Cargo.lock"), &lock)?;
                std::fs::write(&seen, &lock)?;
            }
        }
        Ok(dir)
    }

    /// Builds the entry crate in `dir` and returns the server binary's path.
    pub fn build(&self, entry: Entry, dir: &Path) -> Result<PathBuf> {
        let mut child = self
            .build_command(dir)
            .spawn()
            .context("couldn't run `cargo build`")?;

        let bin = self.bin_name(entry);
        let mut exe = None;
        let stdout = child.stdout.take().expect("stdout is piped");
        for line in BufReader::new(stdout).lines() {
            read_build_message(&line?, &bin, &mut exe);
        }
        let status = child.wait()?;
        if !status.success() {
            bail!("the build failed");
        }
        exe.ok_or_else(|| anyhow!("cargo built no `{bin}` binary"))
    }

    /// Starts building the entry crate in `dir` in the background, like
    /// [`Project::build`], as a [`Build`] that can be cancelled.
    pub fn spawn_build(&self, entry: Entry, dir: &Path) -> Result<Build> {
        let mut cmd = tokio::process::Command::from(self.build_command(dir));
        // Its own process group, so cancelling stops cargo's rustc processes
        // too rather than leaving them writing to the target folder.
        #[cfg(unix)]
        cmd.process_group(0);
        let child = cmd
            .kill_on_drop(true)
            .spawn()
            .context("couldn't run `cargo build`")?;
        Ok(Build {
            child,
            bin: self.bin_name(entry),
        })
    }

    fn build_command(&self, dir: &Path) -> Command {
        let mut cmd = cargo();
        cmd.arg("build")
            .arg("--manifest-path")
            .arg(dir.join("Cargo.toml"))
            .arg("--message-format=json-render-diagnostics")
            .arg("--target-dir")
            .arg(&self.target_dir)
            .current_dir(&self.dir)
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        cmd
    }
}

/// A build of an entry crate running in the background. Dropping it stops
/// the build.
pub struct Build {
    child: tokio::process::Child,
    bin: String,
}

impl Build {
    /// Waits for the build and returns the server binary's path.
    pub async fn finish(&mut self) -> Result<PathBuf> {
        let mut exe = None;
        if let Some(stdout) = self.child.stdout.take() {
            let mut lines = tokio::io::BufReader::new(stdout).lines();
            while let Some(line) = lines.next_line().await? {
                read_build_message(&line, &self.bin, &mut exe);
            }
        }
        let status = self.child.wait().await?;
        if !status.success() {
            bail!("the build failed");
        }
        exe.ok_or_else(|| anyhow!("cargo built no `{}` binary", self.bin))
    }

    /// Stops the build and waits until cargo and its compilers have exited.
    pub async fn cancel(mut self) {
        self.stop();
        let _ = self.child.wait().await;
    }

    fn stop(&mut self) {
        #[cfg(unix)]
        if let Some(pid) = self
            .child
            .id()
            .and_then(|id| libc::pid_t::try_from(id).ok())
        {
            // SAFETY: `kill` has no memory-safety preconditions. The group is
            // the build's own (see `spawn_build`), and it hasn't been reaped.
            unsafe { libc::kill(-pid, libc::SIGTERM) };
            return;
        }
        let _ = self.child.start_kill();
    }
}

impl Drop for Build {
    fn drop(&mut self) {
        // `id` is `None` once the build has been waited for.
        if self.child.id().is_some() {
            self.stop();
        }
    }
}

/// Handles one line of cargo's JSON output: prints compiler messages and
/// records the server binary's path.
fn read_build_message(line: &str, bin: &str, exe: &mut Option<PathBuf>) {
    let Ok(msg) = serde_json::from_str::<serde_json::Value>(line) else {
        return;
    };
    match msg["reason"].as_str() {
        Some("compiler-message") => {
            if let Some(rendered) = msg["message"]["rendered"].as_str() {
                eprint!("{rendered}");
            }
        }
        Some("compiler-artifact") if msg["target"]["name"] == bin => {
            *exe = msg["executable"].as_str().map(PathBuf::from);
        }
        _ => {}
    }
}

/// 32-bit FNV-1a: a small hash that is stable across Rust releases and
/// machines, unlike `DefaultHasher`.
fn fnv1a(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c_9dc5, |h, b| {
        (h ^ u32::from(*b)).wrapping_mul(0x0100_0193)
    })
}

fn toml_str(s: &str) -> String {
    toml::Value::String(s.to_owned()).to_string()
}

fn write_if_changed(path: &Path, contents: &str) -> Result<()> {
    if std::fs::read_to_string(path).ok().as_deref() != Some(contents) {
        std::fs::write(path, contents)
            .with_context(|| format!("couldn't write {}", path.display()))?;
    }
    Ok(())
}
