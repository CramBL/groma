use std::num::NonZeroU64;

use caliper_model::{ForgeDialect, InvalidLabelNameError, LabelName};
use camino::Utf8PathBuf;
use clap::{Args, Parser, Subcommand, ValueEnum};

use crate::logging::LogFormat;

#[derive(Debug, Parser)]
#[command(name = "caliper", version, about)]
pub(crate) struct Cli {
    #[arg(long, global = true, value_enum, default_value_t = LogFormat::Pretty)]
    pub(crate) log_format: LogFormat,
    /// When to color terminal output
    #[arg(long, global = true, value_enum, default_value_t = ColorArgument::Auto)]
    pub(crate) color: ColorArgument,
    #[command(subcommand)]
    pub(crate) command: Command,
}

#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    /// Validate the configuration and print the labels caliper manages
    ValidateConfig(ValidateConfigArguments),
    /// Analyze a local revision range and print the planned labels and findings without contacting a forge
    DryRun(DryRunArguments),
    /// Analyze a pull request's changes without write access and save them for `caliper publish`
    Analyze(AnalyzeArguments),
}

#[derive(Debug, Args)]
pub(crate) struct AnalyzeArguments {
    #[command(flatten)]
    pub(crate) config_source: ConfigSourceArguments,
    /// Base revision, normally the pull request's base branch; defaults like `dry-run`
    #[arg(long)]
    pub(crate) base: Option<String>,
    /// Head revision, normally the pull request's head commit
    #[arg(long, default_value = "HEAD")]
    pub(crate) head: String,
    /// Pull request number, checked against the forge before publishing
    #[arg(long)]
    pub(crate) review_number: Option<NonZeroU64>,
    /// Where to write the analysis artifact
    #[arg(long, default_value = "caliper-analysis.json")]
    pub(crate) output: Utf8PathBuf,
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

#[derive(Debug, Args)]
pub(crate) struct DryRunArguments {
    #[command(flatten)]
    pub(crate) config_source: ConfigSourceArguments,
    /// Base revision; defaults to the stack parent from gh-stack or gh, then origin/HEAD, main or master
    #[arg(long)]
    pub(crate) base: Option<String>,
    /// Head revision
    #[arg(long, default_value = "HEAD")]
    pub(crate) head: String,
    /// Label already on the simulated pull request (repeatable)
    #[arg(long = "existing-label", value_parser = parse_label_name)]
    pub(crate) existing_labels: Vec<LabelName>,
    #[command(flatten)]
    pub(crate) pull_request_body: PullRequestBodyArguments,
    /// Markdown dialect used to preview the summary comment
    #[arg(long, value_enum, default_value_t = ForgeDialectArgument::Github)]
    pub(crate) forge_dialect: ForgeDialectArgument,
    #[arg(long, value_enum, default_value_t = DryRunFormat::Pretty)]
    pub(crate) format: DryRunFormat,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub(crate) enum ForgeDialectArgument {
    Github,
    Gitlab,
    Forgejo,
}

impl From<ForgeDialectArgument> for ForgeDialect {
    fn from(forge_dialect: ForgeDialectArgument) -> Self {
        match forge_dialect {
            ForgeDialectArgument::Github => Self::GitHub,
            ForgeDialectArgument::Gitlab => Self::GitLab,
            ForgeDialectArgument::Forgejo => Self::Forgejo,
        }
    }
}

#[derive(Debug, Args)]
#[group(multiple = false)]
pub(crate) struct PullRequestBodyArguments {
    /// Body of the simulated pull request
    #[arg(long = "pr-body")]
    pub(crate) text: Option<String>,
    /// File containing the body of the simulated pull request
    #[arg(long = "pr-body-file")]
    pub(crate) file: Option<Utf8PathBuf>,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub(crate) enum DryRunFormat {
    Pretty,
    Json,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub(crate) enum ColorArgument {
    Auto,
    Always,
    Never,
}

impl From<ColorArgument> for anstream::ColorChoice {
    fn from(color: ColorArgument) -> Self {
        match color {
            ColorArgument::Auto => Self::Auto,
            ColorArgument::Always => Self::Always,
            ColorArgument::Never => Self::Never,
        }
    }
}

fn parse_label_name(label_name: &str) -> Result<LabelName, InvalidLabelNameError> {
    LabelName::try_from(label_name.to_owned())
}
