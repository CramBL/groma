use std::num::NonZeroU32;
use std::ops::RangeInclusive;

use groma_model::{LineKind, LineNumber};
use tree_sitter::Node;

/// Lines on either side of a syntax error whose classification tree-sitter's recovery may disturb.
const SYNTAX_ERROR_REACH: u32 = 3;

/// The kind of every line in one source file, as its language sees it.
pub(crate) struct ClassifiedSource {
    line_kinds: Vec<LineKind>,
    syntax_errors: Vec<RangeInclusive<u32>>,
}

impl ClassifiedSource {
    pub(super) fn line_kind(&self, LineNumber(line_number): LineNumber) -> LineKind {
        usize::try_from(line_number.get() - 1)
            .ok()
            .and_then(|row| self.line_kinds.get(row).copied())
            .unwrap_or(LineKind::Comment)
    }

    pub(super) fn first_syntax_error_near(
        &self,
        changed_lines: &[LineNumber],
    ) -> Option<LineNumber> {
        self.syntax_errors
            .iter()
            .filter(|error| {
                changed_lines.iter().any(|LineNumber(line)| {
                    let line = line.get();
                    line.saturating_add(SYNTAX_ERROR_REACH) >= *error.start()
                        && line <= error.end().saturating_add(SYNTAX_ERROR_REACH)
                })
            })
            .map(|error| *error.start())
            .min()
            .and_then(NonZeroU32::new)
            .map(LineNumber)
    }
}

#[derive(Clone, Copy)]
pub(crate) enum RowMark {
    Code,
    Documentation,
    Test,
}

#[derive(Clone, Copy, Default)]
struct RowMarks {
    code: bool,
    documentation: bool,
    test: bool,
}

/// What a walk over a syntax tree finds on each row, which decides the kind of its line.
pub(crate) struct SourceMarks {
    rows: Vec<RowMarks>,
    syntax_errors: Vec<RangeInclusive<u32>>,
}

impl SourceMarks {
    pub(crate) fn new(source: &[u8]) -> Self {
        let row_count = source.split(|byte| *byte == b'\n').count();
        Self {
            rows: vec![RowMarks::default(); row_count],
            syntax_errors: Vec::new(),
        }
    }

    pub(crate) fn note_syntax_error(&mut self, node: Node<'_>) {
        if node.is_error() || node.is_missing() {
            let line =
                |row: usize| u32::try_from(row).map_or(u32::MAX, |row| row.saturating_add(1));
            self.syntax_errors
                .push(line(node.start_position().row)..=line(last_row(node)));
        }
    }

    pub(crate) fn mark(&mut self, node: Node<'_>, mark: RowMark) {
        self.mark_from(node.start_position().row, node, mark);
    }

    /// Marks a single 0-indexed row.
    pub(crate) fn mark_row(&mut self, row: usize, mark: RowMark) {
        if let Some(marks) = self.rows.get_mut(row) {
            match mark {
                RowMark::Code => marks.code = true,
                RowMark::Documentation => marks.documentation = true,
                RowMark::Test => marks.test = true,
            }
        }
    }

    /// Marks every row from `start_row` to the last row of `node`.
    pub(crate) fn mark_from(&mut self, start_row: usize, node: Node<'_>, mark: RowMark) {
        let end_row = last_row(node).min(self.rows.len().saturating_sub(1));
        for marks in self.rows.get_mut(start_row..=end_row).into_iter().flatten() {
            match mark {
                RowMark::Code => marks.code = true,
                RowMark::Documentation => marks.documentation = true,
                RowMark::Test => marks.test = true,
            }
        }
    }

    pub(crate) fn finish(self) -> ClassifiedSource {
        let Self {
            rows,
            syntax_errors,
        } = self;
        let line_kinds = rows
            .into_iter()
            .map(
                |RowMarks {
                     code,
                     documentation,
                     test,
                 }| match (test, documentation, code) {
                    (true, _, true) => LineKind::Test,
                    (true, true, false) => LineKind::TestDocumentation,
                    (false, true, _) => LineKind::Documentation,
                    (false, false, true) => LineKind::Production,
                    (_, false, false) => LineKind::Comment,
                },
            )
            .collect();
        ClassifiedSource {
            line_kinds,
            syntax_errors,
        }
    }
}

fn last_row(node: Node<'_>) -> usize {
    let start = node.start_position();
    let end = node.end_position();
    if end.column == 0 && end.row > start.row {
        end.row - 1
    } else {
        end.row
    }
}
