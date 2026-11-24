use std::fs;

use caliper_analyze::RevisionRangeAnalyzer;
use caliper_model::{
    AnalysisReport, EvaluationPlan, ForgeDialect, ForgeState, PublishDecision, ResolvedRevision,
    ReviewMetadata, ReviewStack, RevisionRange,
};
use caliper_render::{render_dry_run_report, render_summary_comment};
use caliper_rules::{build_publish_plan, evaluate};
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
    publish_decision: PublishDecision,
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
    let forge_dialect = ForgeDialect::from(forge_dialect);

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
        .capabilities(forge_dialect.render_capabilities())
        .call();
    let simulated_forge_state = ForgeState {
        base_reference: report.range.merge_base.reference.clone(),
        head_revision: report.range.head.id.clone(),
        review_labels: review_metadata.labels.clone(),
        repository_labels: review_metadata.labels.clone(),
        sticky_comment: None,
    };
    let publish_decision = build_publish_plan()
        .analyzed_range(&report.range)
        .evaluation(&evaluation)
        .rendered_comment(comment)
        .forge_state(&simulated_forge_state)
        .trusted_config(&config)
        .call();

    match format {
        DryRunFormat::Pretty => {
            let display_path = config_path
                .strip_prefix(&working_directory)
                .unwrap_or(&config_path);
            let report_text = render_dry_run_report()
                .report(&report)
                .evaluation(&evaluation)
                .review_metadata(&review_metadata)
                .publish_decision(&publish_decision)
                .config(&config)
                .config_path(display_path.as_str())
                .forge_dialect(forge_dialect)
                .call();
            anstream::print!("{report_text}");
        }
        DryRunFormat::Json => {
            let json = serde_json::to_string_pretty(&DryRunOutput {
                report,
                evaluation,
                publish_decision,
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
