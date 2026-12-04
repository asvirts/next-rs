//! `cargo next start`: run the hyper Adapter's production server, building it
//! first if it's missing or older than the app's sources.

use std::process::Command;

use anyhow::{Context as _, Result};

use crate::build;
use crate::env::{self, Mode};
use crate::project::Project;

pub fn run(host: &str, port: u16) -> Result<()> {
    let project = Project::discover()?;
    // A mistake in next.toml fails at once, even with a build that is up
    // to date.
    next_config::load(&project.dir)?;
    let server = project.hyper_server();
    let built = std::fs::metadata(&server).and_then(|m| m.modified()).ok();
    let stale = match built {
        Some(built) => project.sources_changed_since(built)?,
        None => true,
    };
    if stale {
        eprintln!("   The production build is missing or out of date; building it first.");
        build::build(&project)?;
    }

    let loaded = env::load(&project.dir, Mode::Production)?;
    let mut command = Command::new(&server);
    command
        .args(["--host", host, "--port", &port.to_string()])
        // For its banner: the server doesn't read the files itself.
        .args(["--env-files", &loaded.files.join(",")])
        .envs(loaded.vars)
        .current_dir(&project.dir);
    exec(command).with_context(|| format!("couldn't start {}", server.display()))
}

/// Replaces this process with the server, so signals from a terminal or a
/// process manager reach it directly and its exit status is ours.
#[cfg(unix)]
fn exec(mut command: Command) -> Result<()> {
    use std::os::unix::process::CommandExt as _;
    Err(command.exec().into())
}

/// Runs the server and exits with its status. Ctrl-C reaches it as well,
/// since it shares this console.
#[cfg(not(unix))]
fn exec(mut command: Command) -> Result<()> {
    let status = command.status()?;
    std::process::exit(status.code().unwrap_or(1))
}
