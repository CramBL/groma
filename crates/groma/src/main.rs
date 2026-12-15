mod arguments;
mod commands;
mod config_file;
mod forge_connection;
mod forge_publication;
mod logging;
mod output;
mod publication_output;
mod revision_analysis;
mod working_directory;

use crate::arguments::{Cli, Command};
use clap::Parser as _;
use er::{ErContextExt as _, ErMain};

fn main() -> ErMain {
    let Cli {
        log_format,
        color,
        command,
    } = Cli::parse();
    anstream::ColorChoice::from(color).write_global();
    logging::init_logging(log_format);
    match command {
        Command::ValidateConfig(arguments) => commands::validate_config(arguments).er(())?,
        Command::DryRun(arguments) => commands::dry_run(arguments).er(())?,
        Command::Analyze(arguments) => commands::analyze(arguments).er(())?,
        Command::Publish(arguments) => commands::publish(arguments).er(())?,
        Command::Run(arguments) => commands::run(arguments).er(())?,
    }

    Ok(())
}
