use groma_model::{
    AnalyzedContent, CompositionRule, CompositionTarget, FileAnalysis, LabelDefinition, LabelName,
    LineCounts, PathCategory,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum FileComposition {
    Neutral,
    Documentation,
    Test,
    /// Compatible with both `docs-only` and `tests-only` (defaults to `tests-only` on its own).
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
        docs_only_includes,
        tests_only_includes,
    }: &CompositionRule,
    files: &[FileAnalysis],
) -> Option<LabelDefinition> {
    if !enabled {
        return None;
    }
    let mut shared_composition = None;
    for file_composition in files
        .iter()
        .map(|file| file_composition(file, docs_only_includes, tests_only_includes))
    {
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

fn target_composition(
    target: CompositionTarget,
    docs_only_includes: &[CompositionTarget],
    tests_only_includes: &[CompositionTarget],
) -> FileComposition {
    match (
        docs_only_includes.contains(&target),
        tests_only_includes.contains(&target),
    ) {
        (true, true) => FileComposition::TestDocumentation,
        (true, false) => FileComposition::Documentation,
        (false, true) => FileComposition::Test,
        (false, false) => FileComposition::Mixed,
    }
}

fn file_composition(
    FileAnalysis {
        change: _,
        path_category,
        areas: _,
        excluded_from_size,
        content,
    }: &FileAnalysis,
    docs_only_includes: &[CompositionTarget],
    tests_only_includes: &[CompositionTarget],
) -> FileComposition {
    if *excluded_from_size {
        return FileComposition::Neutral;
    }
    match (path_category, content) {
        (PathCategory::Ci, _) => FileComposition::Ci,
        (PathCategory::Tooling, _) => FileComposition::Tooling,
        (PathCategory::Documentation, AnalyzedContent::Binary) => FileComposition::Documentation,
        (PathCategory::Test, AnalyzedContent::Binary) => FileComposition::Test,
        (PathCategory::Example, AnalyzedContent::Binary) => target_composition(
            CompositionTarget::Examples,
            docs_only_includes,
            tests_only_includes,
        ),
        (PathCategory::Bench, AnalyzedContent::Binary) => target_composition(
            CompositionTarget::Benches,
            docs_only_includes,
            tests_only_includes,
        ),
        (PathCategory::Source, AnalyzedContent::Binary) => FileComposition::Mixed,
        (
            category,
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
                comment: _,
                blank: _,
            } = *line_counts;
            let prod_lines = production.changed_lines();
            let test_lines = test.changed_lines();
            let doc_lines = documentation.changed_lines();
            let test_doc_lines = test_documentation.changed_lines();
            if matches!(category, PathCategory::Example | PathCategory::Bench) && prod_lines > 0 {
                let target = if *category == PathCategory::Example {
                    CompositionTarget::Examples
                } else {
                    CompositionTarget::Benches
                };
                let target_comp =
                    target_composition(target, docs_only_includes, tests_only_includes);
                return match (
                    target_comp,
                    test_lines > 0,
                    doc_lines > 0 || test_doc_lines > 0,
                ) {
                    (FileComposition::Documentation, false, _)
                    | (FileComposition::TestDocumentation, false, true) => {
                        FileComposition::Documentation
                    }
                    (FileComposition::Test, _, false)
                    | (FileComposition::TestDocumentation, true, false) => FileComposition::Test,
                    (FileComposition::TestDocumentation, false, false) => {
                        FileComposition::TestDocumentation
                    }
                    _ => FileComposition::Mixed,
                };
            }
            match (prod_lines, test_lines, doc_lines, test_doc_lines) {
                (0, 0, 0, 0) => FileComposition::Neutral,
                (0, 0, 0, _) => FileComposition::TestDocumentation,
                (0, 0, _, _) => FileComposition::Documentation,
                (0, _, 0, _) => FileComposition::Test,
                _ => FileComposition::Mixed,
            }
        }
    }
}
