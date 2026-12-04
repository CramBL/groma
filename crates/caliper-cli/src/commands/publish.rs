use std::fs;

use caliper_forge::ForgeClient as _;
use caliper_model::{AnalysisArtifact, ReviewNumber, ReviewTarget, RevisionId};
use camino::{Utf8Path, Utf8PathBuf};
use er::{Er, ErContextExt as _, ErResult};

use crate::arguments::{ConfigSourceArguments, PublishArguments};
use crate::config_file::{read_config, resolve_config_path};
use crate::forge_connection::{ForgeConnection, connect_to_forge};
use crate::forge_publication::publish_to_forge;
use crate::publication_output::print_publication;
use crate::working_directory::{current_directory, relative_to};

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
        forge_connection,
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
