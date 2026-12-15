use er::{Er, ErContextExt as _, ErResult};
use groma_forge::ForgeClient as _;
use groma_model::{ForgeReview, ReviewNumber, ReviewTarget};
use groma_vcs::GitVcs;

use crate::arguments::{ConfigSourceArguments, RunArguments};
use crate::config_file::{read_analysis_config, resolve_config_path};
use crate::forge_connection::{ForgeConnection, connect_to_forge};
use crate::forge_publication::publish_to_forge;
use crate::publication_output::print_publication;
use crate::revision_analysis::{AnalyzedRevisions, BaseSelection, analyze_revisions};
use crate::working_directory::{current_directory, relative_to};

#[derive(Er)]
pub(crate) struct RunError {
    pub(crate) review_number: ReviewNumber,
}

pub(crate) fn run(
    RunArguments {
        config_source: ConfigSourceArguments { config_path },
        review_number,
        forge_connection,
        dry_run,
        format,
    }: RunArguments,
) -> ErResult<(), RunError> {
    let review_number = ReviewNumber(review_number);
    let error_context = |()| review_number;

    let working_directory = current_directory().er(error_context)?;
    let config_path = resolve_config_path(config_path, &working_directory).er(error_context)?;
    let (config, analyzer) = read_analysis_config(&config_path).er(error_context)?;

    let ForgeConnection {
        forge,
        runtime,
        repository,
    } = connect_to_forge(forge_connection).er(error_context)?;
    let target = ReviewTarget {
        repository,
        number: review_number,
    };

    let ForgeReview {
        base_reference,
        head_revision,
        metadata: _,
    } = runtime
        .block_on(forge.get_review(&target))
        .er(error_context)?;
    let vcs = GitVcs::discover(&working_directory).er(error_context)?;
    let AnalyzedRevisions {
        report,
        stack_placement: _,
    } = analyze_revisions(
        &vcs,
        &analyzer,
        BaseSelection::PullRequest { base_reference },
        head_revision.as_str(),
    )
    .er(error_context)?;

    let publication = runtime
        .block_on(
            publish_to_forge()
                .forge(&forge)
                .target(&target)
                .report(&report)
                .trusted_config(&config)
                .apply_changes(!dry_run)
                .call(),
        )
        .er(error_context)?;
    print_publication()
        .command_name("run")
        .publication(publication)
        .report(report)
        .dry_run(dry_run)
        .format(format)
        .trusted_config(&config)
        .config_display_path(relative_to(&config_path, &working_directory))
        .forge_dialect(forge.forge_dialect())
        .call()
        .er(error_context)
}
