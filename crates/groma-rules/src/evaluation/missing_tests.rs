use groma_model::{
    AnalyzedContent, FileAnalysis, Finding, LabelDefinition, LineCounts, LineDelta,
    MissingTestsRule, PathCategory, ReviewMetadata,
};

pub(super) fn missing_tests_finding(
    MissingTestsRule {
        enabled,
        min_prod_lines,
        label,
        opt_out_labels,
        opt_out_body_markers,
        severity,
    }: &MissingTestsRule,
    files: &[FileAnalysis],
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
        test_documentation: _,
        comment: _,
        blank: _,
    } = sum_line_counts_checked_for_missing_tests(files);
    let opted_out = labels.iter().any(|label| opt_out_labels.contains(label))
        || opt_out_body_markers
            .iter()
            .any(|marker| body.contains(marker.as_str()));
    let triggered = *enabled
        && production.changed_lines() > *min_prod_lines
        && test.changed_lines() == 0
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

/// Line totals that can trigger the missing-tests rule.
///
/// Only production lines in `Source` files count toward the trigger: CI, example and bench
/// changes are not production code that needs tests, and documentation files never carry
/// production lines. Test lines keep counting from every file, so a change that adds tests
/// anywhere still satisfies the rule.
fn sum_line_counts_checked_for_missing_tests(files: &[FileAnalysis]) -> LineCounts {
    files
        .iter()
        .filter(|file| !file.excluded_from_size)
        .filter_map(|file| match &file.content {
            AnalyzedContent::Binary => None,
            AnalyzedContent::Text {
                analyzer: _,
                line_counts,
                parse_notices: _,
            } => Some((file.path_category, *line_counts)),
        })
        .fold(
            LineCounts::default(),
            |total, (path_category, line_counts)| {
                let LineCounts {
                    production,
                    test,
                    documentation,
                    test_documentation,
                    comment,
                    blank,
                } = line_counts;
                let production = match path_category {
                    PathCategory::Source => production,
                    PathCategory::Test
                    | PathCategory::Documentation
                    | PathCategory::Ci
                    | PathCategory::Example
                    | PathCategory::Bench
                    | PathCategory::Tooling => LineDelta::default(),
                };
                total
                    + LineCounts {
                        production,
                        test,
                        documentation,
                        test_documentation,
                        comment,
                        blank,
                    }
            },
        )
}
