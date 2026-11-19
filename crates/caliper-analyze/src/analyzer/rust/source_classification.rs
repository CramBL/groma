use caliper_model::{AttributePath, LineKind, LineNumber};
use tree_sitter::{Node, Parser};

use super::test_attribute::{AttributeMeaning, attribute_meaning};

pub(super) struct ClassifiedSource {
    line_kinds: Vec<LineKind>,
    pub(super) first_syntax_error: Option<LineNumber>,
}

impl ClassifiedSource {
    pub(super) fn line_kind(&self, LineNumber(line_number): LineNumber) -> LineKind {
        usize::try_from(line_number.get() - 1)
            .ok()
            .and_then(|row| self.line_kinds.get(row).copied())
            .unwrap_or(LineKind::CommentOrBlank)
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
    first_syntax_error_row: Option<usize>,
}

pub(super) fn classify_rust_source(
    source: &[u8],
    test_attributes: &[AttributePath],
) -> ClassifiedSource {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .expect("tree-sitter-rust grammar matches the tree-sitter version");
    let tree = parser
        .parse(source, None)
        .expect("parsing without a timeout or cancellation");

    let row_count = source.split(|byte| *byte == b'\n').count();
    let mut walk = SourceWalk {
        source,
        test_attributes,
        rows: vec![RowMarks::default(); row_count],
        first_syntax_error_row: None,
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
    let first_syntax_error = walk
        .first_syntax_error_row
        .and_then(|row| u32::try_from(row).ok())
        .map(|row| LineNumber(std::num::NonZeroU32::MIN.saturating_add(row)));
    ClassifiedSource {
        line_kinds,
        first_syntax_error,
    }
}

impl SourceWalk<'_> {
    fn visit(&mut self, node: Node<'_>) {
        if node.is_error() || node.is_missing() {
            let row = node.start_position().row;
            self.first_syntax_error_row = Some(
                self.first_syntax_error_row
                    .map_or(row, |first| first.min(row)),
            );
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
                    let run = attribute_run.get_or_insert(AttributeRun {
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
