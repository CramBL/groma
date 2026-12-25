use groma_model::{
    AnalyzedContent, ChangeLineCounts, FileAnalysis, Finding, LabelDefinition, MissingTestsRule,
    MissingTestsSatisfier, ReviewMetadata,
};

pub(super) fn missing_tests_finding(
    MissingTestsRule {
        enabled,
        min_prod_lines,
        label,
        opt_out_labels,
        opt_out_body_markers,
        severity,
        satisfied_by,
    }: &MissingTestsRule,
    files: &[FileAnalysis],
    ReviewMetadata {
        body,
        labels,
        stack: _,
    }: &ReviewMetadata,
) -> Option<(Finding, LabelDefinition)> {
    let counts = sum_counts_checked_for_missing_tests(files);
    let satisfied = satisfied_by.iter().any(|satisfier| {
        let delta = match satisfier {
            MissingTestsSatisfier::Tests => counts.test,
            MissingTestsSatisfier::Examples => counts.examples,
            MissingTestsSatisfier::Benches => counts.benches,
        };
        delta.changed_lines() > 0
    });
    let opted_out = labels.iter().any(|label| opt_out_labels.contains(label))
        || opt_out_body_markers
            .iter()
            .any(|marker| body.contains(marker.as_str()));
    let triggered =
        *enabled && counts.production.changed_lines() > *min_prod_lines && !satisfied && !opted_out;
    triggered.then(|| {
        (
            Finding::MissingTests {
                severity: *severity,
                production_lines: counts.production,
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

/// Line totals checked for the missing-tests rule.
///
/// Only production lines in `Source` files count toward the trigger: CI, tooling, example and
/// bench changes are not production code that needs tests, and documentation files never carry
/// production lines. Test, example and bench buckets are kept intact so `satisfied_by` can
/// check whichever categories count as tests.
fn sum_counts_checked_for_missing_tests(files: &[FileAnalysis]) -> ChangeLineCounts {
    files
        .iter()
        .filter(|file| !file.excluded_from_size)
        .filter_map(|file| match &file.content {
            AnalyzedContent::Binary => None,
            AnalyzedContent::Text {
                analyzer: _,
                line_counts,
                parse_notices: _,
            } => Some(ChangeLineCounts::from_path_category_and_line_counts(
                file.path_category,
                *line_counts,
            )),
        })
        .fold(ChangeLineCounts::default(), |total, counts| total + counts)
}
