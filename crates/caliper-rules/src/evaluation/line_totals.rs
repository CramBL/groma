use caliper_model::{AnalyzedContent, FileAnalysis, LineCounts, LineDelta};

pub(super) fn line_totals_counted_for_size(files: &[FileAnalysis]) -> LineCounts {
    files
        .iter()
        .filter(|file| !file.excluded_from_size)
        .filter_map(|file| match &file.content {
            AnalyzedContent::Binary => None,
            AnalyzedContent::Text {
                analyzer: _,
                line_counts,
                parse_notices: _,
            } => Some(*line_counts),
        })
        .fold(LineCounts::default(), sum_line_counts)
}

fn sum_line_counts(left: LineCounts, right: LineCounts) -> LineCounts {
    let LineCounts {
        production,
        test,
        documentation,
        comment_or_blank,
    } = left;
    LineCounts {
        production: sum_line_deltas(production, right.production),
        test: sum_line_deltas(test, right.test),
        documentation: sum_line_deltas(documentation, right.documentation),
        comment_or_blank: sum_line_deltas(comment_or_blank, right.comment_or_blank),
    }
}

fn sum_line_deltas(
    LineDelta { added, deleted }: LineDelta,
    LineDelta {
        added: other_added,
        deleted: other_deleted,
    }: LineDelta,
) -> LineDelta {
    LineDelta {
        added: added.saturating_add(other_added),
        deleted: deleted.saturating_add(other_deleted),
    }
}

pub(super) fn changed_lines(LineDelta { added, deleted }: LineDelta) -> u32 {
    added.saturating_add(deleted)
}
