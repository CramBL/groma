use camino::Utf8PathBuf;
use clap::{Args, Parser, Subcommand};

use crate::logging::LogFormat;

#[derive(Debug, Parser)]
#[command(name = "caliper", version, about)]
pub(crate) struct Cli {
    #[arg(long, global = true, value_enum, default_value_t = LogFormat::Pretty)]
    pub(crate) log_format: LogFormat,
    #[command(subcommand)]
    pub(crate) command: Command,
}

#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    /// Validate the configuration and print the labels caliper manages
    ValidateConfig(ValidateConfigArguments),
}

#[derive(Debug, Args)]
pub(crate) struct ValidateConfigArguments {
    #[command(flatten)]
    pub(crate) config_source: ConfigSourceArguments,
}

#[derive(Debug, Args)]
pub(crate) struct ConfigSourceArguments {
    /// Path to the config file; otherwise discovered as .github/caliper.toml or .caliper.toml
    #[arg(long = "config", env = "CALIPER_CONFIG")]
    pub(crate) config_path: Option<Utf8PathBuf>,
}
