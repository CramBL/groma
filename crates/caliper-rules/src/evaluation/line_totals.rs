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
        .fold(LineCounts::default(), |total, line_counts| {
            total + line_counts
        })
}

pub(super) fn changed_lines(LineDelta { added, deleted }: LineDelta) -> u32 {
    added.saturating_add(deleted)
}
