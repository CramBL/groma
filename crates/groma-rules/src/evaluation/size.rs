use groma_model::{BoundedSizeThreshold, LabelDefinition, SizeAssessment, SizeRule};

pub(super) fn assess_size(
    SizeRule {
        enabled,
        thresholds,
    }: &SizeRule,
    counted_lines: u32,
) -> Option<(SizeAssessment, LabelDefinition)> {
    if !enabled {
        return None;
    }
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
