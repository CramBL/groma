use caliper_model::{AnalysisReport, Config, EvaluationPlan, ReviewMetadata, RulesConfig};
use er::{Er, ErContextExt as _, ErResult};

use super::area_labels::area_labels;
use super::composition::composition_label;
use super::line_totals::line_totals_counted_for_size;
use super::missing_tests::missing_tests_finding;
use super::size::assess_size;

#[derive(Er)]
pub struct EvaluateError;

#[tracing::instrument(skip_all)]
pub fn evaluate(
    AnalysisReport {
        generated_at: _,
        range: _,
        files,
    }: &AnalysisReport,
    Config {
        schema_version: _,
        workspace,
        paths: _,
        rust: _,
        rules:
            RulesConfig {
                size,
                composition,
                missing_tests,
            },
        publish: _,
    }: &Config,
    review_metadata: &ReviewMetadata,
) -> ErResult<EvaluationPlan, EvaluateError> {
    let line_totals = line_totals_counted_for_size(files);
    let mut desired_labels = area_labels(workspace, files).er(())?;
    let mut findings = Vec::new();

    let size = assess_size(size, line_totals).map(|(size_assessment, size_label)| {
        desired_labels.push(size_label);
        size_assessment
    });
    desired_labels.extend(composition_label(composition, files));
    if let Some((finding, label)) =
        missing_tests_finding(missing_tests, line_totals, review_metadata)
    {
        findings.push(finding);
        desired_labels.push(label);
    }

    Ok(EvaluationPlan {
        desired_labels,
        size,
        findings,
    })
}
