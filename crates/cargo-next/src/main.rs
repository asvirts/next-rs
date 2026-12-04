//! `cargo next`: the next.rs command line.

mod build;
mod dev;
mod env;
mod new;
mod overlay;
mod process;
mod project;
mod start;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use next_config::Adapter;

#[derive(Parser)]
#[command(name = "cargo", bin_name = "cargo")]
enum Cargo {
    /// next.rs: build and run next.rs apps.
    #[command(version, subcommand)]
    Next(Command),
}

#[derive(Subcommand)]
enum Command {
    /// Create a new next.rs app in a new folder.
    New {
        /// The app's name, which is also its folder and crate name.
        name: String,
        /// Depend on the next.rs crates in this local checkout instead of
        /// crates.io (for working on next.rs itself, or before it's published).
        #[arg(long, value_name = "DIR")]
        next_path: Option<PathBuf>,
    },
    /// Serve the app in development mode, rebuilding as you edit.
    Dev {
        /// The port to listen on: `[dev] port` in next.toml, or 3000.
        #[arg(short, long)]
        port: Option<u16>,
        /// The host to listen on: `[dev] host` in next.toml, or `localhost`.
        /// `0.0.0.0` listens on every interface, so other devices can open
        /// it.
        #[arg(short = 'H', long, visible_alias = "host")]
        hostname: Option<String>,
    },
    /// Build the app for production: a self-host server with its static
    /// files beside it, in target/next/hyper/.
    Build {
        /// The Adapter to build for: `adapter` in next.toml, or `hyper`.
        #[arg(long, value_name = "NAME")]
        adapter: Option<Adapter>,
    },
    /// Serve the production build, building it first if it's out of date.
    Start {
        /// The port to listen on.
        #[arg(short, long, default_value_t = 3000)]
        port: u16,
        /// The host to listen on. Every interface by default, as `next start`
        /// listens.
        #[arg(short = 'H', long, visible_alias = "host", default_value = "0.0.0.0")]
        hostname: String,
    },
}

fn main() -> ExitCode {
    let Cargo::Next(command) = Cargo::parse();
    let result = match command {
        Command::New { name, next_path } => new::run(&name, next_path.as_deref()),
        Command::Dev { port, hostname } => dev::run(hostname, port),
        Command::Build { adapter } => build::run(adapter),
        Command::Start { port, hostname } => start::run(&hostname, port),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::FAILURE
        }
    }
}
