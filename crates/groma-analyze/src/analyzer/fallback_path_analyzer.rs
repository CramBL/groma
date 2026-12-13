use camino::Utf8Path;
use groma_model::{LineKind, LineNumber, PathCategory};

use super::{FileAnalyzer, LineClassification, LineClassificationInput, SourceLines};

#[derive(Clone, Copy, Debug, Default)]
pub struct FallbackPathAnalyzer;

impl FallbackPathAnalyzer {
    #[must_use]
    pub fn line_kind(
        path_category: PathCategory,
        source: SourceLines<'_>,
        line_number: LineNumber,
    ) -> LineKind {
        match path_category {
            PathCategory::Test => LineKind::Test,
            PathCategory::Documentation => LineKind::Documentation,
            PathCategory::Source
            | PathCategory::Ci
            | PathCategory::Example
            | PathCategory::Bench
            | PathCategory::Tooling => {
                if source.is_blank(line_number) {
                    LineKind::CommentOrBlank
                } else {
                    LineKind::Production
                }
            }
        }
    }
}

impl FileAnalyzer for FallbackPathAnalyzer {
    fn name(&self) -> &'static str {
        "fallback-path"
    }

    fn supports(&self, _path: &Utf8Path) -> bool {
        true
    }

    fn classify_lines(
        &self,
        LineClassificationInput {
            path_category,
            module_gates: _,
            deleted_base_lines,
            added_head_lines,
            base_source,
            head_source,
        }: LineClassificationInput<'_>,
    ) -> LineClassification {
        LineClassification {
            line_counts: LineClassification::count()
                .deleted_base_lines(deleted_base_lines)
                .added_head_lines(added_head_lines)
                .base_line_kind(|line_number| {
                    Self::line_kind(path_category, base_source, line_number)
                })
                .head_line_kind(|line_number| {
                    Self::line_kind(path_category, head_source, line_number)
                })
                .call(),
            parse_notices: Vec::new(),
        }
    }
}
