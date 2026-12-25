use std::num::NonZeroU64;

use camino::Utf8PathBuf;
use clap::{Args, Parser, Subcommand, ValueEnum};
use groma_model::{
    ForgeDialect, InvalidLabelNameError, InvalidRepositoryPathError, InvalidRevisionIdError,
    LabelName, RepositoryPath, RevisionId,
};

use crate::logging::LogFormat;

#[derive(Debug, Parser)]
#[command(name = "groma", version, about)]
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
    /// Validate the configuration and print the labels groma manages
    ValidateConfig(ValidateConfigArguments),
    /// Analyze a local revision range and print the planned labels and findings without contacting a forge
    DryRun(DryRunArguments),
    /// Analyze a pull request's changes without write access and save them for `groma publish`
    Analyze(AnalyzeArguments),
    /// Apply labels and the summary comment from an analysis artifact using the trusted config
    Publish(PublishArguments),
    /// Analyze a pull request against its base on the forge and publish in one step
    Run(RunArguments),
}

#[derive(Debug, Args)]
pub(crate) struct RunArguments {
    #[command(flatten)]
    pub(crate) config_source: ConfigSourceArguments,
    /// Pull request number
    #[arg(long)]
    pub(crate) review_number: NonZeroU64,
    #[command(flatten)]
    pub(crate) forge_connection: ForgeConnectionArguments,
    /// Read the forge and print the planned changes without applying them
    #[arg(long)]
    pub(crate) dry_run: bool,
    #[arg(long, value_enum, default_value_t = OutputFormat::Pretty)]
    pub(crate) format: OutputFormat,
}

#[derive(Debug, Args)]
pub(crate) struct PublishArguments {
    #[command(flatten)]
    pub(crate) config_source: ConfigSourceArguments,
    /// Analysis artifact written by `groma analyze`
    #[arg(long, default_value = "groma-analysis.json")]
    pub(crate) artifact: Utf8PathBuf,
    /// Head commit of the run that wrote the artifact, e.g. `github.event.workflow_run.head_sha`
    #[arg(long, value_parser = parse_revision_id)]
    pub(crate) expected_head: RevisionId,
    /// Pull request number; defaults to the number recorded in the artifact
    #[arg(long)]
    pub(crate) review_number: Option<NonZeroU64>,
    #[command(flatten)]
    pub(crate) forge_connection: ForgeConnectionArguments,
    /// Read the forge and print the planned changes without applying them
    #[arg(long)]
    pub(crate) dry_run: bool,
    #[arg(long, value_enum, default_value_t = OutputFormat::Pretty)]
    pub(crate) format: OutputFormat,
}

#[derive(Debug, Args)]
pub(crate) struct ForgeConnectionArguments {
    /// Repository as `owner/name`
    #[arg(long, env = "GITHUB_REPOSITORY", value_parser = parse_repository_path)]
    pub(crate) repository: RepositoryPath,
    /// Base URL of the GitHub REST API
    #[arg(long, env = "GITHUB_API_URL", default_value = "https://api.github.com")]
    pub(crate) api_url: String,
    /// Name of the environment variable holding the API token
    #[arg(long, default_value = "GITHUB_TOKEN")]
    pub(crate) token_env: String,
}

#[derive(Debug, Args)]
pub(crate) struct AnalyzeArguments {
    #[command(flatten)]
    pub(crate) config_source: ConfigSourceArguments,
    /// Base revision, normally the pull request's base branch; defaults like `dry-run`
    #[arg(long, env = "BASE_REF")]
    pub(crate) base: Option<String>,
    /// Head revision, normally the pull request's head commit
    #[arg(long, env = "HEAD_SHA", default_value = "HEAD")]
    pub(crate) head: String,
    /// Pull request number, checked against the forge before publishing
    #[arg(long, env = "PULL_REQUEST_NUMBER")]
    pub(crate) review_number: Option<NonZeroU64>,
    /// Where to write the analysis artifact
    #[arg(long, default_value = "groma-analysis.json")]
    pub(crate) output: Utf8PathBuf,
}

#[derive(Debug, Args)]
pub(crate) struct ValidateConfigArguments {
    #[command(flatten)]
    pub(crate) config_source: ConfigSourceArguments,
}

#[derive(Debug, Args)]
pub(crate) struct ConfigSourceArguments {
    /// Path to the config file; otherwise discovered as .github/groma.toml or .groma.toml
    #[arg(long = "config", env = "GROMA_CONFIG")]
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
    /// Show per-file attribution breakdown (`tree` or `table`; defaults to `tree`)
    #[arg(long, value_enum, num_args = 0..=1, default_missing_value = "tree")]
    pub(crate) explain: Option<ExplainFormatArgument>,
    /// Filter `--explain` output to these area labels (repeatable; implies `--explain=tree`)
    #[arg(long = "area", value_parser = parse_label_name)]
    pub(crate) areas: Vec<LabelName>,
    #[arg(long, value_enum, default_value_t = OutputFormat::Pretty)]
    pub(crate) format: OutputFormat,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub(crate) enum ExplainFormatArgument {
    Tree,
    Table,
}

impl From<ExplainFormatArgument> for groma_render::ExplainFormat {
    fn from(format: ExplainFormatArgument) -> Self {
        match format {
            ExplainFormatArgument::Tree => Self::Tree,
            ExplainFormatArgument::Table => Self::Table,
        }
    }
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
pub(crate) enum OutputFormat {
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

fn parse_revision_id(revision_id: &str) -> Result<RevisionId, InvalidRevisionIdError> {
    RevisionId::try_from(revision_id.to_owned())
}

fn parse_repository_path(
    repository_path: &str,
) -> Result<RepositoryPath, InvalidRepositoryPathError> {
    RepositoryPath::try_from(repository_path.to_owned())
}

fn parse_label_name(label_name: &str) -> Result<LabelName, InvalidLabelNameError> {
    LabelName::try_from(label_name.to_owned())
}
