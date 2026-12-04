mod arguments;
mod commands;
mod config_file;
mod forge_connection;
mod forge_publication;
mod logging;
mod publication_output;
mod revision_analysis;
mod working_directory;

use std::process::ExitCode;

use clap::Parser as _;
use er::ErPresentationExt as _;

use crate::arguments::{Cli, Command};

fn main() -> ExitCode {
    let Cli {
        log_format,
        color,
        command,
    } = Cli::parse();
    anstream::ColorChoice::from(color).write_global();
    logging::init_logging(log_format);
    let outcome = match command {
        Command::ValidateConfig(arguments) => commands::validate_config(arguments).er_report(),
        Command::DryRun(arguments) => commands::dry_run(arguments).er_report(),
        Command::Analyze(arguments) => commands::analyze(arguments).er_report(),
        Command::Publish(arguments) => commands::publish(arguments).er_report(),
        Command::Run(arguments) => commands::run(arguments).er_report(),
    };
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(report) => {
            anstream::eprintln!("Error: {report}");
            ExitCode::FAILURE
        }
    }
}
