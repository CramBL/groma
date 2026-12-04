use std::env::{self, VarError};
use std::fs;

use caliper_forge::{ForgeClient as _, GitHubForge};
use caliper_model::{
    AnalysisArtifact, AnalysisReport, EvaluationPlan, PublishDecision, ReviewNumber, ReviewTarget,
    RevisionId,
};
use caliper_render::render_terminal_report;
use camino::{Utf8Path, Utf8PathBuf};
use er::{Er, ErContextExt as _, ErResult};
use serde::Serialize;

use crate::arguments::{
    ConfigSourceArguments, ForgeConnectionArguments, OutputFormat, PublishArguments,
};
use crate::config_file::{read_config, resolve_config_path};
use crate::forge_publication::{ForgePublication, publish_to_forge};
use crate::working_directory::current_directory;

#[derive(Serialize)]
struct PublishOutput {
    report: AnalysisReport,
    evaluation: EvaluationPlan,
    publish_decision: PublishDecision,
    applied: bool,
}

#[derive(Er)]
pub(crate) struct PublishError {
    pub(crate) artifact: Utf8PathBuf,
    pub(crate) expected_head: RevisionId,
}

#[derive(Er)]
pub(crate) struct ArtifactHeadMismatchError {
    pub(crate) expected_head: RevisionId,
    pub(crate) artifact_head: RevisionId,
    pub(crate) msg: &'static str,
}

#[derive(Er)]
pub(crate) struct MissingReviewNumberError {
    pub(crate) msg: &'static str,
}

pub(crate) fn publish(
    PublishArguments {
        config_source: ConfigSourceArguments { config_path },
        artifact,
        expected_head,
        review_number,
        forge_connection:
            ForgeConnectionArguments {
                repository,
                api_url,
                token_env,
            },
        dry_run,
        format,
    }: PublishArguments,
) -> ErResult<(), PublishError> {
    let requested = (artifact.clone(), expected_head.clone());
    let error_context = |()| requested.clone();

    let working_directory = current_directory().er(error_context)?;
    let config_path = resolve_config_path(config_path, &working_directory).er(error_context)?;
    let trusted_config = read_config(&config_path).er(error_context)?;

    let AnalysisArtifact {
        schema_version: _,
        review_number: recorded_review_number,
        report,
    } = read_artifact(&artifact).er(error_context)?;
    let artifact_head = &report.range.head.id;
    if *artifact_head != expected_head {
        return Err(ArtifactHeadMismatchError::new(
            expected_head,
            artifact_head.clone(),
            "the artifact was not produced for the expected head commit",
        ))
        .er(error_context);
    }
    let Some(number) = review_number.map(ReviewNumber).or(recorded_review_number) else {
        return Err(MissingReviewNumberError::new(
            "pass --review-number or analyze with --review-number",
        ))
        .er(error_context);
    };
    let target = ReviewTarget { repository, number };

    let forge = GitHubForge::builder()
        .api_base_url(&api_url)
        .token(read_token(&token_env).er(error_context)?)
        .build()
        .er(error_context)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .er(error_context)?;
    let ForgePublication {
        review_metadata,
        evaluation,
        publish_decision,
        applied,
    } = runtime
        .block_on(
            publish_to_forge()
                .forge(&forge)
                .target(&target)
                .report(&report)
                .trusted_config(&trusted_config)
                .apply_changes(!dry_run)
                .call(),
        )
        .er(error_context)?;

    match format {
        OutputFormat::Pretty => {
            let heading = match (&publish_decision, dry_run) {
                (_, true) => "caliper publish --dry-run (NO CHANGES APPLIED)",
                (PublishDecision::Apply { plan: _ }, false) => "caliper publish (CHANGES APPLIED)",
                (PublishDecision::SkipStale { staleness: _ }, false) => {
                    "caliper publish (SKIPPED, NO CHANGES APPLIED)"
                }
            };
            let report_text = render_terminal_report()
                .heading(heading)
                .report(&report)
                .evaluation(&evaluation)
                .review_metadata(&review_metadata)
                .publish_decision(&publish_decision)
                .config(&trusted_config)
                .config_path(display_path(&config_path, &working_directory).as_str())
                .forge_dialect(forge.forge_dialect())
                .call();
            anstream::print!("{report_text}");
        }
        OutputFormat::Json => {
            let json = serde_json::to_string_pretty(&PublishOutput {
                report,
                evaluation,
                publish_decision,
                applied,
            })
            .er(error_context)?;
            println!("{json}");
        }
    }
    Ok(())
}

fn display_path<'path>(path: &'path Utf8Path, working_directory: &Utf8Path) -> &'path Utf8Path {
    path.strip_prefix(working_directory).unwrap_or(path)
}

#[derive(Er)]
pub(crate) struct ReadArtifactError {
    pub(crate) path: Utf8PathBuf,
}

fn read_artifact(path: &Utf8Path) -> ErResult<AnalysisArtifact, ReadArtifactError> {
    let json = fs::read_to_string(path).er(path)?;
    serde_json::from_str(&json).er(path)
}

#[derive(Er)]
pub(crate) enum ReadTokenError {
    Missing { variable: String },
    NotUnicode { variable: String },
}

fn read_token(variable: &str) -> Result<String, ReadTokenError> {
    match env::var(variable) {
        Ok(token) if !token.is_empty() => Ok(token),
        Ok(_) | Err(VarError::NotPresent) => Err(ReadTokenError::missing(variable)),
        Err(VarError::NotUnicode(_)) => Err(ReadTokenError::not_unicode(variable)),
    }
}
