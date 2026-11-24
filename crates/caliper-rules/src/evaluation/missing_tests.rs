use caliper_model::{Finding, LabelDefinition, LineCounts, MissingTestsRule, ReviewMetadata};

use super::line_totals::changed_lines;

pub(super) fn missing_tests_finding(
    MissingTestsRule {
        enabled,
        min_prod_lines,
        label,
        opt_out_labels,
        opt_out_body_markers,
        severity,
    }: &MissingTestsRule,
    line_totals: LineCounts,
    ReviewMetadata {
        body,
        labels,
        stack: _,
    }: &ReviewMetadata,
) -> Option<(Finding, LabelDefinition)> {
    let LineCounts {
        production,
        test,
        documentation: _,
        comment_or_blank: _,
    } = line_totals;
    let opted_out = labels.iter().any(|label| opt_out_labels.contains(label))
        || opt_out_body_markers
            .iter()
            .any(|marker| body.contains(marker.as_str()));
    let triggered = *enabled
        && changed_lines(production) > *min_prod_lines
        && changed_lines(test) == 0
        && !opted_out;
    triggered.then(|| {
        (
            Finding::MissingTests {
                severity: *severity,
                production_lines: production,
                min_prod_lines: *min_prod_lines,
                opt_out_labels: opt_out_labels.clone(),
                opt_out_body_markers: opt_out_body_markers.clone(),
            },
            LabelDefinition {
                name: label.clone(),
                color: None,
                description: None,
            },
        )
    })
}
