use groma_model::{
    BoundedSizeThreshold, ChangeLineCounts, LabelDefinition, SizeAssessment, SizeMultipliers,
    SizeRule,
};

pub(super) fn assess_size(
    SizeRule {
        enabled,
        multipliers,
        thresholds,
    }: &SizeRule,
    line_totals: ChangeLineCounts,
    count_blank_lines: bool,
) -> Option<(SizeAssessment, LabelDefinition)> {
    if !enabled {
        return None;
    }
    let weighted_lines = weighted_lines(*multipliers, line_totals, count_blank_lines);
    let label = thresholds
        .bounded()
        .iter()
        .find(
            |BoundedSizeThreshold {
                 label: _,
                 max_lines,
             }| weighted_lines <= *max_lines,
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
            counted_lines: line_totals.changed_lines(count_blank_lines),
            weighted_lines,
            label: label.name.clone(),
        },
        label,
    ))
}

fn weighted_lines(
    SizeMultipliers {
        production: production_multiplier,
        tests,
        docs,
        comments,
        ci: ci_multiplier,
        tooling: tooling_multiplier,
        examples: examples_multiplier,
        benches: benches_multiplier,
        blank_lines,
    }: SizeMultipliers,
    ChangeLineCounts {
        production,
        test,
        documentation,
        ci,
        tooling,
        examples,
        benches,
        comment,
        blank,
    }: ChangeLineCounts,
    count_blank_lines: bool,
) -> u32 {
    let mut weighted_lines = production_multiplier.weigh(production)
        + tests.weigh(test)
        + docs.weigh(documentation)
        + comments.weigh(comment)
        + ci_multiplier.weigh(ci)
        + tooling_multiplier.weigh(tooling)
        + examples_multiplier.weigh(examples)
        + benches_multiplier.weigh(benches);
    if count_blank_lines {
        weighted_lines += blank_lines.weigh(blank);
    }
    round_to_lines(weighted_lines)
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "multipliers are never negative, and the cast saturates"
)]
fn round_to_lines(weighted_lines: f64) -> u32 {
    weighted_lines.round() as u32
}
