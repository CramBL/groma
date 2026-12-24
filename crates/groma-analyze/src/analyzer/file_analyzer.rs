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
        base_source: SourceLines<'_>,
        head_source: SourceLines<'_>,
        mut base_line_kind: impl FnMut(LineNumber) -> LineKind,
        mut head_line_kind: impl FnMut(LineNumber) -> LineKind,
    ) -> LineCounts {
        let mut line_counts = LineCounts::default();
        let base_blank_lines = base_source.blank_lines();
        for line_number in deleted_base_lines {
            let line_kind = if is_blank(&base_blank_lines, *line_number) {
                LineKind::Blank
            } else {
                base_line_kind(*line_number)
            };
            delta_for(&mut line_counts, line_kind).deleted += 1;
        }
        let head_blank_lines = head_source.blank_lines();
        for line_number in added_head_lines {
            let line_kind = if is_blank(&head_blank_lines, *line_number) {
                LineKind::Blank
            } else {
                head_line_kind(*line_number)
            };
            delta_for(&mut line_counts, line_kind).added += 1;
        }
        line_counts
    }
}

fn is_blank(blank_lines: &[bool], LineNumber(line_number): LineNumber) -> bool {
    usize::try_from(line_number.get() - 1)
        .ok()
        .and_then(|row| blank_lines.get(row).copied())
        .unwrap_or(true)
}

fn delta_for(line_counts: &mut LineCounts, line_kind: LineKind) -> &mut LineDelta {
    let LineCounts {
        production,
        test,
        documentation,
        test_documentation,
        comment,
        blank,
    } = line_counts;
    match line_kind {
        LineKind::Production => production,
        LineKind::Test => test,
        LineKind::Documentation => documentation,
        LineKind::TestDocumentation => test_documentation,
        LineKind::Comment => comment,
        LineKind::Blank => blank,
    }
}
