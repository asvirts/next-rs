//! `cargo next`: the next.rs command line.

mod dev;
mod new;
mod project;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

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
        /// The port to listen on.
        #[arg(short, long, default_value_t = 3000)]
        port: u16,
    },
}

fn main() -> ExitCode {
    let Cargo::Next(command) = Cargo::parse();
    let result = match command {
        Command::New { name, next_path } => new::run(&name, next_path.as_deref()),
        Command::Dev { port } => dev::run(port),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::FAILURE
        }
    }
}
