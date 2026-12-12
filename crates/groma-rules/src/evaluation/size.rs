use groma_model::{
    BoundedSizeThreshold, ChangeLineCounts, LabelDefinition, SizeAssessment, SizeRule,
};

pub(super) fn assess_size(
    SizeRule {
        enabled,
        thresholds,
    }: &SizeRule,
    line_totals: ChangeLineCounts,
) -> Option<(SizeAssessment, LabelDefinition)> {
    if !enabled {
        return None;
    }
    // Every changed line counts, whatever it is: code, documentation, comments and CI alike.
    let counted_lines = line_totals.changed_lines();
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
