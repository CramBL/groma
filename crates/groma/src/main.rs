mod arguments;
mod commands;
mod config_file;
mod logging;
mod revision_analysis;
mod working_directory;

use clap::Parser as _;
use er::{ErContextExt as _, ErMain};

use crate::arguments::{Cli, Command};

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
    }
    Ok(())
}
