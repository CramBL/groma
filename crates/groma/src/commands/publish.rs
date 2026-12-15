use std::fs;

use camino::{Utf8Path, Utf8PathBuf};
use er::{Er, ErContextExt as _, ErResult, er_bail};
use groma_forge::ForgeClient as _;
use groma_model::{AnalysisArtifact, ReviewNumber, ReviewTarget, RevisionId};

use crate::arguments::{ConfigSourceArguments, PublishArguments};
use crate::config_file::{read_config, resolve_config_path};
use crate::forge_connection::{ForgeConnection, connect_to_forge};
use crate::forge_publication::publish_to_forge;
use crate::publication_output::print_publication;
use crate::working_directory::{current_directory, relative_to};

#[derive(Er)]
pub(crate) enum PublishError {
    Failed {
        artifact: Utf8PathBuf,
        expected_head: RevisionId,
    },
    HeadMismatch {
        artifact: Utf8PathBuf,
        expected_head: RevisionId,
        artifact_head: RevisionId,
    },
    MissingReviewNumber {
        artifact: Utf8PathBuf,
        msg: &'static str,
    },
}

pub(crate) fn publish(
    PublishArguments {
        config_source: ConfigSourceArguments { config_path },
        artifact,
        expected_head,
        review_number,
        forge_connection,
        dry_run,
        format,
    }: PublishArguments,
) -> ErResult<(), PublishError> {
    let error_context = || PublishError::failed(&artifact, expected_head.clone());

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
        er_bail!(PublishError::head_mismatch(
            &artifact,
            expected_head.clone(),
            artifact_head.clone(),
        ));
    }
    let Some(number) = review_number.map(ReviewNumber).or(recorded_review_number) else {
        er_bail!(PublishError::missing_review_number(
            &artifact,
            "pass --review-number or analyze with --review-number",
        ));
    };
    let ForgeConnection {
        forge,
        runtime,
        repository,
    } = connect_to_forge(forge_connection).er(error_context)?;
    let target = ReviewTarget { repository, number };
    let publication = runtime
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
    print_publication()
        .command_name("publish")
        .publication(publication)
        .report(report)
        .dry_run(dry_run)
        .format(format)
        .trusted_config(&trusted_config)
        .config_display_path(relative_to(&config_path, &working_directory))
        .forge_dialect(forge.forge_dialect())
        .call()
        .er(error_context)
}

#[derive(Er)]
pub(crate) struct ReadArtifactError {
    pub(crate) path: Utf8PathBuf,
}

fn read_artifact(path: &Utf8Path) -> ErResult<AnalysisArtifact, ReadArtifactError> {
    let json = fs::read_to_string(path).er(path)?;
    serde_json::from_str(&json).er(path)
}
