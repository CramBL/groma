use caliper_model::{BoundedSizeThreshold, LabelDefinition, LineCounts, SizeAssessment, SizeRule};

use super::line_totals::changed_lines;

pub(super) fn assess_size(
    SizeRule {
        enabled,
        thresholds,
    }: &SizeRule,
    line_totals: LineCounts,
) -> Option<(SizeAssessment, LabelDefinition)> {
    if !enabled {
        return None;
    }
    let LineCounts {
        production,
        test,
        documentation: _,
        comment_or_blank: _,
    } = line_totals;
    let counted_lines = changed_lines(production).saturating_add(changed_lines(test));
    let label = thresholds
        .bounded()
        .iter()
        .find(
            |BoundedSizeThreshold {
                 label: _,
                 max_lines,
             }| counted_lines <= *max_lines,
        )
        .map_or_else(
            || thresholds.unbounded(),
            |BoundedSizeThreshold {
                 label,
                 max_lines: _,
             }| label,
        )
        .clone();
    Some((
        SizeAssessment {
            counted_lines,
            label: label.name.clone(),
        },
        label,
    ))
}
