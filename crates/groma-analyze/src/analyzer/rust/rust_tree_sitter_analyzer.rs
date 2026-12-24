use camino::Utf8Path;
use groma_model::{
    AttributePath, LineKind, LineNumber, ParseNotice, PathCategory, RevisionSide, RustConfig,
};

use super::source_classification::{ClassifiedSource, classify_rust_source};
use crate::{
    FallbackPathAnalyzer, FileAnalyzer, LineClassification, LineClassificationInput, ModuleGates,
    SourceLines,
};

#[derive(Clone, Debug)]
pub struct RustTreeSitterAnalyzer {
    test_attributes: Vec<AttributePath>,
}

impl RustTreeSitterAnalyzer {
    #[must_use]
    pub fn new(RustConfig { test_attributes }: &RustConfig) -> Self {
        Self {
            test_attributes: test_attributes.clone(),
        }
    }

    fn classify_side(
        &self,
        side: RevisionSide,
        path_category: PathCategory,
        source: SourceLines<'_>,
        changed_lines: &[LineNumber],
        parse_notices: &mut Vec<ParseNotice>,
    ) -> Option<ClassifiedSource> {
        if changed_lines.is_empty() || path_category == PathCategory::Documentation {
            return None;
        }
        let classified = match classify_rust_source(source.as_bytes(), &self.test_attributes) {
            Ok(classified) => classified,
            Err(error) => {
                parse_notices.push(ParseNotice {
                    side,
                    message: format!(
                        "tree-sitter could not parse the file, lines were classified by path\n{}",
                        error.er_report()
                    ),
                });
                return None;
            }
        };
        if let Some(line_number) = classified.first_syntax_error_near(changed_lines) {
            parse_notices.push(ParseNotice {
                side,
                message: format!(
                    "syntax error near line {}, lines around it may be misclassified",
                    line_number.0
                ),
            });
        }
        Some(classified)
    }
}

impl FileAnalyzer for RustTreeSitterAnalyzer {
    fn name(&self) -> &'static str {
        "rust-tree-sitter"
    }

    fn supports(&self, path: &Utf8Path) -> bool {
        path.extension() == Some("rs")
    }

    fn classify_lines(&self, input: LineClassificationInput<'_>) -> LineClassification {
        let LineClassificationInput {
            path_category,
            module_gates:
                ModuleGates {
                    base_test_only,
                    head_test_only,
                },
            deleted_base_lines,
            added_head_lines,
            base_source,
            head_source,
        } = input;
        let category = |test_only: bool| {
            if test_only {
                PathCategory::Test
            } else {
                path_category
            }
        };
        let base_category = category(base_test_only);
        let head_category = category(head_test_only);
        let mut parse_notices = Vec::new();
        let base = self.classify_side(
            RevisionSide::Base,
            base_category,
            base_source,
            deleted_base_lines,
            &mut parse_notices,
        );
        let head = self.classify_side(
            RevisionSide::Head,
            head_category,
            head_source,
            added_head_lines,
            &mut parse_notices,
        );
        let line_kind = |path_category: PathCategory,
                         classified: Option<&ClassifiedSource>,
                         source: SourceLines<'_>,
                         line_number: LineNumber| {
            classified.map_or_else(
                || FallbackPathAnalyzer::line_kind(path_category, source, line_number),
                |classified| match (path_category, classified.line_kind(line_number)) {
                    (PathCategory::Test, LineKind::Production) => LineKind::Test,
                    (PathCategory::Test, LineKind::Documentation) => LineKind::TestDocumentation,
                    (_, line_kind) => line_kind,
                },
            )
        };
        LineClassification {
            line_counts: LineClassification::count()
                .deleted_base_lines(deleted_base_lines)
                .added_head_lines(added_head_lines)
                .base_line_kind(|line_number| {
                    line_kind(base_category, base.as_ref(), base_source, line_number)
                })
                .head_line_kind(|line_number| {
                    line_kind(head_category, head.as_ref(), head_source, line_number)
                })
                .call(),
            parse_notices,
        }
    }
}
