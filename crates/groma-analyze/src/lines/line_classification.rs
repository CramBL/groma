use camino::Utf8Path;
use groma_model::{
    LineCounts, LineDelta, LineKind, LineNumber, ParseNotice, PathCategory, RevisionSide,
};

use super::ClassifiedSource;
use crate::language::{Language, Languages};

/// The changed lines of one side of a file.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ChangedSide<'input> {
    pub(crate) side: RevisionSide,
    pub(crate) path: Option<&'input Utf8Path>,
    pub(crate) lines: &'input [LineNumber],
    pub(crate) source: &'input [u8],
    /// Whether the file is test code here, whatever its path category says.
    pub(crate) test_only: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct LineClassification {
    pub(crate) line_counts: LineCounts,
    pub(crate) parse_notices: Vec<ParseNotice>,
}

impl LineClassification {
    /// Counts the changed lines by kind. Lines are classified by their path category alone when
    /// the file is in no known language.
    pub(crate) fn classify_changed_lines(
        languages: &Languages,
        path_category: PathCategory,
        sides: [ChangedSide<'_>; 2],
    ) -> Self {
        let mut classification = Self::default();
        for side in sides {
            classification.add_side(languages, path_category, side);
        }
        classification
    }

    fn add_side(
        &mut self,
        languages: &Languages,
        path_category: PathCategory,
        ChangedSide {
            side,
            path,
            lines,
            source,
            test_only,
        }: ChangedSide<'_>,
    ) {
        let path_category = if test_only {
            PathCategory::Test
        } else {
            path_category
        };
        let classified = path
            .filter(|_| !lines.is_empty() && path_category != PathCategory::Documentation)
            .and_then(|path| {
                let language = languages.find_language_by_source_path(path)?;
                self.classify_source(language, path, side, lines, source)
            });
        let blank_lines: Vec<bool> = source
            .split(|byte| *byte == b'\n')
            .map(|line| line.iter().all(u8::is_ascii_whitespace))
            .collect();
        for line_number in lines {
            let line_kind = if is_blank(&blank_lines, *line_number) {
                LineKind::Blank
            } else {
                classified.as_ref().map_or_else(
                    || path_category_to_line_kind(path_category),
                    |classified| {
                        apply_path_category_to_line_kind(
                            path_category,
                            classified.line_kind(*line_number),
                        )
                    },
                )
            };
            let delta = line_delta_mut(&mut self.line_counts, line_kind);
            match side {
                RevisionSide::Base => delta.deleted += 1,
                RevisionSide::Head => delta.added += 1,
            }
        }
    }

    fn classify_source(
        &mut self,
        language: &dyn Language,
        path: &Utf8Path,
        side: RevisionSide,
        lines: &[LineNumber],
        source: &[u8],
    ) -> Option<ClassifiedSource> {
        let classified = match language.classify_source(path, source) {
            Ok(classified) => classified,
            Err(error) => {
                self.parse_notices.push(ParseNotice {
                    side,
                    message: format!(
                        "tree-sitter could not parse the file, lines were classified by path\n{}",
                        error.er_report()
                    ),
                });
                return None;
            }
        };
        if let Some(line_number) = classified.first_syntax_error_near(lines) {
            self.parse_notices.push(ParseNotice {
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

fn path_category_to_line_kind(path_category: PathCategory) -> LineKind {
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

/// The kind of a classified line, given that everything in a test file is there for tests.
fn apply_path_category_to_line_kind(path_category: PathCategory, line_kind: LineKind) -> LineKind {
    match (path_category, line_kind) {
        (PathCategory::Test, LineKind::Production) => LineKind::Test,
        (PathCategory::Test, LineKind::Documentation) => LineKind::TestDocumentation,
        (_, line_kind) => line_kind,
    }
}

fn is_blank(blank_lines: &[bool], LineNumber(line_number): LineNumber) -> bool {
    usize::try_from(line_number.get() - 1)
        .ok()
        .and_then(|row| blank_lines.get(row).copied())
        .unwrap_or(true)
}

fn line_delta_mut(line_counts: &mut LineCounts, line_kind: LineKind) -> &mut LineDelta {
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
