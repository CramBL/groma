use std::fs;

use caliper_analyze::RevisionRangeAnalyzer;
use caliper_model::{
    AnalysisReport, EvaluationPlan, ForgeDialect, ResolvedRevision, ReviewMetadata, ReviewStack,
    RevisionRange,
};
use caliper_render::render_summary_comment;
use caliper_rules::evaluate;
use caliper_vcs::{BaseRef, GitVcs, StackPlacement, VcsProvider, resolve_base_ref};
use camino::Utf8PathBuf;
use er::{Er, ErContextExt as _, ErResult};
use jiff::Timestamp;
use serde::Serialize;

use crate::arguments::{
    ConfigSourceArguments, DryRunArguments, DryRunFormat, PullRequestBodyArguments,
};
use crate::config_file::{read_config, resolve_config_path};
use crate::working_directory::current_directory;

#[derive(Serialize)]
struct DryRunOutput {
    report: AnalysisReport,
    evaluation: EvaluationPlan,
    comment: String,
}

#[derive(Er)]
pub(crate) struct DryRunError;

pub(crate) fn dry_run(
    DryRunArguments {
        config_source: ConfigSourceArguments { config_path },
        base,
        head,
        existing_labels,
        pull_request_body,
        forge_dialect,
        format,
    }: DryRunArguments,
) -> ErResult<(), DryRunError> {
    let working_directory = current_directory().er(())?;
    let config_path = resolve_config_path(config_path, &working_directory).er(())?;
    let config = read_config(&config_path).er(())?;

    let vcs = GitVcs::discover(&working_directory).er(())?;
    let BaseRef {
        reference: base,
        source: base_source,
        stack_placement,
    } = resolve_base_ref(&vcs, base, &head).er(())?;
    let review_metadata = ReviewMetadata {
        body: read_pull_request_body(pull_request_body).er(())?,
        labels: existing_labels,
        stack: stack_placement.map(
            |StackPlacement {
                 position,
                 size,
                 trunk_branch,
             }| ReviewStack {
                position,
                size,
                parent_reference: base.clone(),
                trunk_reference: trunk_branch,
            },
        ),
    };
    let range = RevisionRange {
        base_source,
        merge_base: ResolvedRevision {
            id: vcs.resolve_merge_base(&base, &head).er(())?,
            reference: base,
        },
        head: ResolvedRevision {
            id: vcs.resolve_revision(&head).er(())?,
            reference: head,
        },
    };

    let report = RevisionRangeAnalyzer::new(&config)
        .er(())?
        .analyze(&vcs, range, Timestamp::now())
        .er(())?;
    let evaluation = evaluate(&report, &config, &review_metadata).er(())?;
    let comment = render_summary_comment()
        .report(&report)
        .evaluation(&evaluation)
        .review_metadata(&review_metadata)
        .config(&config)
        .capabilities(ForgeDialect::from(forge_dialect).render_capabilities())
        .call();

    match format {
        DryRunFormat::Json => {
            let json = serde_json::to_string_pretty(&DryRunOutput {
                report,
                evaluation,
                comment,
            })
            .er(())?;
            println!("{json}");
        }
    }
    Ok(())
}

#[derive(Er)]
pub(crate) struct ReadPullRequestBodyError {
    pub(crate) path: Option<Utf8PathBuf>,
}

fn read_pull_request_body(
    PullRequestBodyArguments { text, file }: PullRequestBodyArguments,
) -> ErResult<String, ReadPullRequestBodyError> {
    match (text, file) {
        (Some(text), _) => Ok(text),
        (None, Some(path)) => fs::read_to_string(&path).er(|()| ReadPullRequestBodyError {
            path: Some(path.clone()),
        }),
        (None, None) => Ok(String::new()),
    }
}
