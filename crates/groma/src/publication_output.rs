use std::io;

use camino::Utf8Path;
use er::{Er, ErContextExt as _, ErResult};
use groma_model::{AnalysisReport, Config, EvaluationPlan, ForgeDialect, PublishDecision};
use groma_render::render_terminal_report;
use serde::Serialize;

use crate::arguments::OutputFormat;
use crate::forge_publication::ForgePublication;
use crate::output::write_output;

#[derive(Serialize)]
struct PublicationOutput {
    report: AnalysisReport,
    evaluation: EvaluationPlan,
    publish_decision: PublishDecision,
    applied: bool,
}

#[derive(Er)]
pub(crate) struct PrintPublicationError {
    pub(crate) applied: bool,
}

#[bon::builder]
pub(crate) fn print_publication(
    command_name: &str,
    publication: ForgePublication,
    report: AnalysisReport,
    dry_run: bool,
    format: OutputFormat,
    trusted_config: &Config,
    config_display_path: &Utf8Path,
    forge_dialect: ForgeDialect,
) -> ErResult<(), PrintPublicationError> {
    let ForgePublication {
        review_metadata,
        evaluation,
        publish_decision,
        applied,
    } = publication;
    match format {
        OutputFormat::Pretty => {
            let outcome = match (&publish_decision, dry_run) {
                (_, true) => "--dry-run (NO CHANGES APPLIED)",
                (PublishDecision::Apply { plan: _ }, false) => "(CHANGES APPLIED)",
                (PublishDecision::SkipStale { staleness: _ }, false) => {
                    "(SKIPPED, NO CHANGES APPLIED)"
                }
            };
            let report_text = render_terminal_report()
                .heading(&format!("groma {command_name} {outcome}"))
                .report(&report)
                .evaluation(&evaluation)
                .review_metadata(&review_metadata)
                .publish_decision(&publish_decision)
                .config(trusted_config)
                .config_path(config_display_path.as_str())
                .forge_dialect(forge_dialect)
                .call();

            write_output(anstream::stdout().lock(), &report_text).er(applied)
        }
        OutputFormat::Json => {
            let json = serde_json::to_string_pretty(&PublicationOutput {
                report,
                evaluation,
                publish_decision,
                applied,
            })
            .er(applied)?;

            write_output(io::stdout().lock(), &(json + "\n")).er(applied)
        }
    }
}
