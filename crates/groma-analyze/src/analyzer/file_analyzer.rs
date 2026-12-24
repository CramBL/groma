use camino::Utf8Path;
use groma_model::{LineCounts, LineDelta, LineKind, LineNumber, ParseNotice, PathCategory};

use super::SourceLines;

pub trait FileAnalyzer: Send + Sync + std::fmt::Debug {
    fn name(&self) -> &'static str;

    fn supports(&self, path: &Utf8Path) -> bool;

    fn classify_lines(&self, input: LineClassificationInput<'_>) -> LineClassification;
}

/// Whether each side of a file is included through a `cfg(test)` `mod` declaration, in which
/// case its code and documentation count as test code and test documentation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModuleGates {
    pub base_test_only: bool,
    pub head_test_only: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct LineClassificationInput<'input> {
    pub path_category: PathCategory,
    pub module_gates: ModuleGates,
    pub deleted_base_lines: &'input [LineNumber],
    pub added_head_lines: &'input [LineNumber],
    pub base_source: SourceLines<'input>,
    pub head_source: SourceLines<'input>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LineClassification {
    pub line_counts: LineCounts,
    pub parse_notices: Vec<ParseNotice>,
}

#[bon::bon]
impl LineClassification {
    #[builder]
    pub fn count(
        deleted_base_lines: &[LineNumber],
        added_head_lines: &[LineNumber],
        mut base_line_kind: impl FnMut(LineNumber) -> LineKind,
        mut head_line_kind: impl FnMut(LineNumber) -> LineKind,
    ) -> LineCounts {
        let mut line_counts = LineCounts::default();
        for line_number in deleted_base_lines {
            delta_for(&mut line_counts, base_line_kind(*line_number)).deleted += 1;
        }
        for line_number in added_head_lines {
            delta_for(&mut line_counts, head_line_kind(*line_number)).added += 1;
        }
        line_counts
    }
}

fn delta_for(line_counts: &mut LineCounts, line_kind: LineKind) -> &mut LineDelta {
    let LineCounts {
        production,
        test,
        documentation,
        test_documentation,
        comment_or_blank,
    } = line_counts;
    match line_kind {
        LineKind::Production => production,
        LineKind::Test => test,
        LineKind::Documentation => documentation,
        LineKind::TestDocumentation => test_documentation,
        LineKind::CommentOrBlank => comment_or_blank,
    }
}
