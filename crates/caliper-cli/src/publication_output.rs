use caliper_model::{AnalysisReport, Config, EvaluationPlan, ForgeDialect, PublishDecision};
use caliper_render::render_terminal_report;
use camino::Utf8Path;
use er::{Er, ErContextExt as _, ErResult};
use serde::Serialize;

use crate::arguments::OutputFormat;
use crate::forge_publication::ForgePublication;

#[derive(Serialize)]
struct PublicationOutput {
    report: AnalysisReport,
    evaluation: EvaluationPlan,
    publish_decision: PublishDecision,
    applied: bool,
}

#[derive(Er)]
pub(crate) struct PrintPublicationError;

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
                .heading(&format!("caliper {command_name} {outcome}"))
                .report(&report)
                .evaluation(&evaluation)
                .review_metadata(&review_metadata)
                .publish_decision(&publish_decision)
                .config(trusted_config)
                .config_path(config_display_path.as_str())
                .forge_dialect(forge_dialect)
                .call();
            anstream::print!("{report_text}");
        }
        OutputFormat::Json => {
            let json = serde_json::to_string_pretty(&PublicationOutput {
                report,
                evaluation,
                publish_decision,
                applied,
            })
            .er(())?;
            println!("{json}");
        }
    }
    Ok(())
}
