use std::num::NonZeroU32;
use std::ops::RangeInclusive;

use groma_model::{AttributePath, LineKind, LineNumber};
use tree_sitter::{Node, Parser};

use super::test_attribute::{AttributeMeaning, attribute_meaning};

/// Lines on either side of a syntax error whose classification tree-sitter's recovery may disturb.
const SYNTAX_ERROR_REACH: u32 = 3;

pub(super) struct ClassifiedSource {
    line_kinds: Vec<LineKind>,
    syntax_errors: Vec<RangeInclusive<u32>>,
}

impl ClassifiedSource {
    pub(super) fn line_kind(&self, LineNumber(line_number): LineNumber) -> LineKind {
        usize::try_from(line_number.get() - 1)
            .ok()
            .and_then(|row| self.line_kinds.get(row).copied())
            .unwrap_or(LineKind::CommentOrBlank)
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

struct AttributeRun {
    start_row: usize,
    is_test_only: bool,
}

#[derive(Clone, Copy, Default)]
struct RowMarks {
    code: bool,
    documentation: bool,
    test: bool,
}

struct SourceWalk<'source> {
    source: &'source [u8],
    test_attributes: &'source [AttributePath],
    rows: Vec<RowMarks>,
    syntax_errors: Vec<RangeInclusive<u32>>,
}

pub(super) fn classify_rust_source(
    source: &[u8],
    test_attributes: &[AttributePath],
) -> Option<ClassifiedSource> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .ok()?;
    let tree = parser.parse(source, None)?;

    let row_count = source.split(|byte| *byte == b'\n').count();
    let mut walk = SourceWalk {
        source,
        test_attributes,
        rows: vec![RowMarks::default(); row_count],
        syntax_errors: Vec::new(),
    };
    walk.visit(tree.root_node());

    let line_kinds = walk
        .rows
        .iter()
        .map(
            |RowMarks {
                 code,
                 documentation,
                 test,
             }| match (test, documentation, code) {
                (true, _, _) => LineKind::Test,
                (false, true, _) => LineKind::Documentation,
                (false, false, true) => LineKind::Production,
                (false, false, false) => LineKind::CommentOrBlank,
            },
        )
        .collect();
    Some(ClassifiedSource {
        line_kinds,
        syntax_errors: walk.syntax_errors,
    })
}

impl SourceWalk<'_> {
    fn visit(&mut self, node: Node<'_>) {
        if node.is_error() || node.is_missing() {
            let line =
                |row: usize| u32::try_from(row).map_or(u32::MAX, |row| row.saturating_add(1));
            self.syntax_errors
                .push(line(node.start_position().row)..=line(last_row(node)));
        }
        match node.kind() {
            "line_comment" | "block_comment" => {
                let is_doc_comment = node.child_by_field_name("outer").is_some()
                    || node.child_by_field_name("inner").is_some();
                if is_doc_comment {
                    self.mark(node, |marks| marks.documentation = true);
                }
                return;
            }
            "attribute_item" | "inner_attribute_item"
                if matches!(
                    attribute_meaning(node, self.source, self.test_attributes),
                    AttributeMeaning::Documentation
                ) =>
            {
                self.mark(node, |marks| marks.documentation = true);
                return;
            }
            _ => {}
        }
        if node.child_count() == 0 {
            if !node.is_missing() {
                self.mark(node, |marks| marks.code = true);
            }
            return;
        }

        let mut attribute_run: Option<AttributeRun> = None;
        let mut cursor = node.walk();
        let children: Vec<Node<'_>> = node.children(&mut cursor).collect();
        for child in children {
            match child.kind() {
                "attribute_item" => {
                    let is_test_only = matches!(
                        attribute_meaning(child, self.source, self.test_attributes),
                        AttributeMeaning::TestOnly
                    );
                    let run = attribute_run.get_or_insert_with(|| AttributeRun {
                        start_row: child.start_position().row,
                        is_test_only: false,
                    });
                    run.is_test_only |= is_test_only;
                }
                "inner_attribute_item" => {
                    if let AttributeMeaning::TestOnly =
                        attribute_meaning(child, self.source, self.test_attributes)
                    {
                        self.mark(node, |marks| marks.test = true);
                    }
                }
                "line_comment" | "block_comment" => {}
                _ => {
                    if let Some(AttributeRun {
                        start_row,
                        is_test_only: true,
                    }) = attribute_run.take()
                    {
                        self.mark_rows(start_row, last_row(child), |marks| marks.test = true);
                    }
                    attribute_run = None;
                }
            }
            self.visit(child);
        }
    }

    fn mark(&mut self, node: Node<'_>, apply: impl Fn(&mut RowMarks)) {
        self.mark_rows(node.start_position().row, last_row(node), apply);
    }

    fn mark_rows(&mut self, start_row: usize, end_row: usize, apply: impl Fn(&mut RowMarks)) {
        let end_row = end_row.min(self.rows.len().saturating_sub(1));
        for marks in self.rows.get_mut(start_row..=end_row).into_iter().flatten() {
            apply(marks);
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
