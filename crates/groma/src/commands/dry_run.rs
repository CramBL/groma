use std::fs;
use std::io;

use camino::Utf8PathBuf;
use er::{Er, ErContextExt as _, ErResult};
use groma_model::{
    AnalysisReport, EvaluationPlan, ForgeDialect, ForgeState, PublishDecision, ReviewMetadata,
    ReviewStack,
};
use groma_render::{ExplainFormat, render_summary_comment, render_terminal_report};
use groma_rules::{build_publish_plan, evaluate};
use groma_vcs::{GitVcs, StackPlacement};
use serde::Serialize;

use crate::arguments::{
    ConfigSourceArguments, DryRunArguments, OutputFormat, PullRequestBodyArguments,
};
use crate::config_file::{read_analysis_config, resolve_config_path};
use crate::output::write_output;
use crate::revision_analysis::{AnalyzedRevisions, BaseSelection, analyze_revisions};
use crate::working_directory::{current_directory, relative_to};

#[derive(Serialize)]
struct DryRunOutput {
    report: AnalysisReport,
    evaluation: EvaluationPlan,
    publish_decision: PublishDecision,
}

#[derive(Er)]
pub(crate) struct DryRunError {
    pub(crate) requested_base: Option<String>,
    pub(crate) head: String,
}

pub(crate) fn dry_run(
    DryRunArguments {
        config_source: ConfigSourceArguments { config_path },
        base,
        head,
        existing_labels,
        pull_request_body,
        forge_dialect,
        explain,
        areas,
        format,
    }: DryRunArguments,
) -> ErResult<(), DryRunError> {
    let error_context = |()| (base.clone(), &head);
    let working_directory = current_directory().er(error_context)?;
    let config_path = resolve_config_path(config_path, &working_directory).er(error_context)?;
    let (config, analyzer) = read_analysis_config(&config_path).er(error_context)?;
    let forge_dialect = ForgeDialect::from(forge_dialect);

    let vcs = GitVcs::discover(&working_directory).er(error_context)?;
    let AnalyzedRevisions {
        report,
        stack_placement,
    } = analyze_revisions(
        &vcs,
        &analyzer,
        BaseSelection::Resolve {
            explicit_base: base.clone(),
        },
        &head,
    )
    .er(error_context)?;
    let review_metadata = ReviewMetadata {
        body: read_pull_request_body(pull_request_body).er(error_context)?,
        labels: existing_labels,
        stack: stack_placement.map(
            |StackPlacement {
                 position,
                 size,
                 trunk_branch,
             }| ReviewStack {
                position,
                size,
                parent_reference: report.range.merge_base.reference.clone(),
                trunk_reference: trunk_branch,
            },
        ),
    };
    let evaluation = evaluate(&report, &config, &review_metadata).er(error_context)?;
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
        OutputFormat::Pretty => {
            let display_path = relative_to(&config_path, &working_directory);
            let explain = explain
                .map(ExplainFormat::from)
                .or_else(|| (!areas.is_empty()).then_some(ExplainFormat::Tree));
            let report_text = render_terminal_report()
                .heading("groma dry-run (NO CHANGES APPLIED)")
                .report(&report)
                .evaluation(&evaluation)
                .review_metadata(&review_metadata)
                .publish_decision(&publish_decision)
                .config(&config)
                .config_path(display_path.as_str())
                .forge_dialect(forge_dialect)
                .maybe_explain(explain)
                .area_filter(&areas)
                .call();

            write_output(anstream::stdout().lock(), &report_text).er(error_context)
        }
        OutputFormat::Json => {
            let json = serde_json::to_string_pretty(&DryRunOutput {
                report,
                evaluation,
                publish_decision,
            })
            .er(error_context)?;

            write_output(io::stdout().lock(), &(json + "\n")).er(error_context)
        }
    }
}

#[derive(Er)]
pub(crate) struct ReadPullRequestBodyError {
    pub(crate) path: Utf8PathBuf,
}

fn read_pull_request_body(
    PullRequestBodyArguments { text, file }: PullRequestBodyArguments,
) -> ErResult<String, ReadPullRequestBodyError> {
    match (text, file) {
        (Some(text), _) => Ok(text),
        (None, Some(path)) => fs::read_to_string(&path).er(&path),
        (None, None) => Ok(String::new()),
    }
}
