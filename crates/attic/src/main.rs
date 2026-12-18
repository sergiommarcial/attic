//! `attic`: an offline disk explorer for macOS.

mod commands;
mod launchd;
mod suggest;
mod tui;

use std::process::ExitCode;

use attic_core::kernel::{Level, Paths, now, record};
use attic_core::suggestions::{LIST_LEN, SystemProbe};
use clap::{Parser, Subcommand};

/// See where your disk space went and clean it up.
#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Run the background service (launchd starts this; you rarely need to).
    Daemon,
    /// Scan the disk once, in the foreground.
    Scan,
    /// Show whether the service runs, the last scan, and unreadable folders.
    Status,
    /// Print what could be cleaned, without the terminal app.
    Suggest {
        /// Print one JSON document instead of text.
        #[arg(long)]
        json: bool,
        /// Show each item's rank score and where nested items sit.
        #[arg(long)]
        explain: bool,
        /// The most top-level items to list.
        #[arg(long, default_value_t = LIST_LEN)]
        limit: usize,
    },
    /// Start the service at login.
    Install,
    /// Stop the service and remove it from login.
    Uninstall,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = Paths::from_env().and_then(|paths| match cli.command {
        None => tui::run(&paths),
        Some(Command::Install) => launchd::install(&paths),
        Some(Command::Uninstall) => launchd::uninstall(&paths),
        Some(Command::Daemon) => commands::daemon(&paths),
        Some(Command::Scan) => commands::scan(&paths),
        Some(Command::Status) => commands::status(&paths),
        Some(Command::Suggest {
            json,
            explain,
            limit,
        }) => suggest::run(
            &paths,
            now(),
            &SystemProbe,
            suggest::Options {
                format: if json {
                    suggest::Format::Json
                } else {
                    suggest::Format::Text
                },
                explain,
                limit,
            },
            &mut std::io::stdout().lock(),
        ),
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            record(
                Level::Error,
                &format!("attic: {e}"),
                "attic: stopped with an error",
            );
            ExitCode::FAILURE
        }
    }
}
