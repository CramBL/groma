use camino::Utf8Path;
use groma_model::{LineKind, PathCategory};

use super::{FileAnalyzer, LineClassification, LineClassificationInput};

#[derive(Clone, Copy, Debug, Default)]
pub struct FallbackPathAnalyzer;

impl FallbackPathAnalyzer {
    #[must_use]
    pub fn line_kind(path_category: PathCategory) -> LineKind {
        match path_category {
            PathCategory::Test => LineKind::Test,
            PathCategory::Documentation => LineKind::Documentation,
            PathCategory::Source
            | PathCategory::Ci
            | PathCategory::Example
            | PathCategory::Bench
            | PathCategory::Tooling => LineKind::Production,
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
                .base_source(base_source)
                .head_source(head_source)
                .base_line_kind(|_| Self::line_kind(path_category))
                .head_line_kind(|_| Self::line_kind(path_category))
                .call(),
            parse_notices: Vec::new(),
        }
    }
}
