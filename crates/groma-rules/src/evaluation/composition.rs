use groma_model::{
    AnalyzedContent, CompositionRule, FileAnalysis, LabelDefinition, LabelName, LineCounts,
    PathCategory,
};

use super::line_totals::changed_lines;

#[derive(Clone, Copy, PartialEq, Eq)]
enum FileComposition {
    Neutral,
    Documentation,
    Test,
    /// Only documentation inside test code, which also fits a docs-only change.
    TestDocumentation,
    Ci,
    Tooling,
    Mixed,
}

pub(super) fn composition_label(
    CompositionRule {
        enabled,
        docs_only_label,
        tests_only_label,
        ci_only_label,
        tooling_only_label,
    }: &CompositionRule,
    files: &[FileAnalysis],
) -> Option<LabelDefinition> {
    if !enabled {
        return None;
    }
    let mut shared_composition = None;
    for file_composition in files.iter().map(file_composition) {
        match (file_composition, shared_composition) {
            (FileComposition::Neutral, _) => {}
            (FileComposition::Mixed, _) => return None,
            (file_composition, None) => shared_composition = Some(file_composition),
            (file_composition, Some(shared)) if file_composition == shared => {}
            (
                FileComposition::TestDocumentation,
                Some(FileComposition::Documentation | FileComposition::Test),
            ) => {}
            (
                FileComposition::Documentation | FileComposition::Test,
                Some(FileComposition::TestDocumentation),
            ) => shared_composition = Some(file_composition),
            (_, Some(_)) => return None,
        }
    }
    let label: &LabelName = match shared_composition? {
        FileComposition::Documentation => docs_only_label,
        FileComposition::Test | FileComposition::TestDocumentation => tests_only_label,
        FileComposition::Ci => ci_only_label,
        FileComposition::Tooling => tooling_only_label,
        FileComposition::Neutral | FileComposition::Mixed => return None,
    };
    Some(LabelDefinition {
        name: label.clone(),
        color: None,
        description: None,
    })
}

fn file_composition(
    FileAnalysis {
        change: _,
        path_category,
        areas: _,
        excluded_from_size,
        content,
    }: &FileAnalysis,
) -> FileComposition {
    if *excluded_from_size {
        return FileComposition::Neutral;
    }
    match (path_category, content) {
        (PathCategory::Ci, _) => FileComposition::Ci,
        (PathCategory::Tooling, _) => FileComposition::Tooling,
        (PathCategory::Documentation, AnalyzedContent::Binary) => FileComposition::Documentation,
        (PathCategory::Test, AnalyzedContent::Binary) => FileComposition::Test,
        (
            PathCategory::Source | PathCategory::Example | PathCategory::Bench,
            AnalyzedContent::Binary,
        ) => FileComposition::Mixed,
        (
            _,
            AnalyzedContent::Text {
                analyzer: _,
                line_counts,
                parse_notices: _,
            },
        ) => {
            let LineCounts {
                production,
                test,
                documentation,
                test_documentation,
                comment_or_blank: _,
            } = *line_counts;
            match (
                changed_lines(production),
                changed_lines(test),
                changed_lines(documentation),
                changed_lines(test_documentation),
            ) {
                (0, 0, 0, 0) => FileComposition::Neutral,
                (0, 0, 0, _) => FileComposition::TestDocumentation,
                (0, 0, _, _) => FileComposition::Documentation,
                (0, _, 0, _) => FileComposition::Test,
                _ => FileComposition::Mixed,
            }
        }
    }
}
