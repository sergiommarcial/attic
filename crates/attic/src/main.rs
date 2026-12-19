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
        /// Print one JSON document instead of text (beta: fields may change in a minor release).
        #[arg(long)]
        json: bool,
        /// Show each item's rank score, and list the big candidates left out and why (beta).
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
            suggest::Options::from_flags(json, explain, limit),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Command {
        Cli::try_parse_from(std::iter::once("attic").chain(args.iter().copied()))
            .unwrap()
            .command
            .unwrap()
    }

    #[test]
    fn suggest_defaults_to_text_and_the_apps_list_length() {
        let Command::Suggest {
            json,
            explain,
            limit,
        } = parse(&["suggest"])
        else {
            panic!("not the suggest command");
        };
        assert!(!json && !explain);
        assert_eq!(limit, LIST_LEN);
    }

    #[test]
    fn suggest_takes_json_explain_and_a_limit() {
        let Command::Suggest {
            json,
            explain,
            limit,
        } = parse(&["suggest", "--json", "--explain", "--limit", "3"])
        else {
            panic!("not the suggest command");
        };
        assert!(json && explain);
        assert_eq!(limit, 3);
    }

    #[test]
    fn explain_help_says_it_lists_what_was_left_out() {
        use clap::CommandFactory;
        let cmd = Cli::command();
        let suggest = cmd.find_subcommand("suggest").unwrap();
        let explain = suggest
            .get_arguments()
            .find(|a| a.get_id() == "explain")
            .unwrap();
        let help = explain.get_help().unwrap().to_string();
        assert!(help.contains("left out"), "{help}");
    }

    #[test]
    fn the_beta_flags_say_so_in_their_help_and_nothing_else_does() {
        use clap::CommandFactory;
        let cmd = Cli::command();
        let suggest = cmd.find_subcommand("suggest").unwrap();
        let marked: Vec<String> = suggest
            .get_arguments()
            .filter(|a| a.get_help().is_some_and(|h| h.to_string().contains("beta")))
            .map(|a| a.get_id().to_string())
            .collect();
        assert_eq!(marked, ["json", "explain"]);
        for sub in cmd.get_subcommands() {
            let about = sub.get_about().map(|a| a.to_string()).unwrap_or_default();
            assert!(!about.contains("beta"), "{about}");
        }
    }

    #[test]
    fn a_limit_that_is_not_a_number_is_refused() {
        assert!(Cli::try_parse_from(["attic", "suggest", "--limit", "many"]).is_err());
    }
}
