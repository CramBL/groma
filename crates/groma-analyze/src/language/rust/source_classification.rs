use er::ErResult;
use groma_model::AttributePath;
use tree_sitter::Node;

use super::rust_language::parse_rust;
use super::test_attribute::{
    AttributeMeaning, attribute_meaning, is_comment, leading_attributes,
    test_only_attributes_start_row,
};
use crate::language::parser::ParseSourceError;
use crate::lines::{ClassifiedSource, RowMark, SourceMarks};

struct SourceWalk<'source> {
    source: &'source [u8],
    test_attributes: &'source [AttributePath],
    marks: SourceMarks,
}

pub(super) fn classify_rust_source(
    source: &[u8],
    test_attributes: &[AttributePath],
) -> ErResult<ClassifiedSource, ParseSourceError> {
    let tree = parse_rust(source)?;
    let mut walk = SourceWalk {
        source,
        test_attributes,
        marks: SourceMarks::new(source),
    };
    walk.visit(tree.root_node());
    Ok(walk.marks.finish())
}

impl SourceWalk<'_> {
    fn visit(&mut self, node: Node<'_>) {
        self.marks.note_syntax_error(node);
        match node.kind() {
            "line_comment" | "block_comment" => {
                let is_doc_comment = node.child_by_field_name("outer").is_some()
                    || node.child_by_field_name("inner").is_some();
                if is_doc_comment {
                    self.marks.mark(node, RowMark::Documentation);
                }
                return;
            }
            "line_outer_doc_comment" | "block_outer_doc_comment" => {
                self.marks.mark(node, RowMark::Documentation);
                return;
            }
            "attribute_item" | "inner_attribute_item"
                if matches!(
                    attribute_meaning(node, self.source, self.test_attributes),
                    AttributeMeaning::Documentation
                ) =>
            {
                self.marks.mark(node, RowMark::Documentation);
                return;
            }
            _ => {}
        }
        if node.child_count() == 0 {
            if !node.is_missing() {
                self.marks.mark(node, RowMark::Code);
            }
            return;
        }

        let leading = leading_attributes(node);
        if let Some(start_row) = leading.and_then(|attributes| self.test_only_start_row(attributes))
        {
            self.marks.mark_from(start_row, node, RowMark::Test);
        }
        let mut test_only_attributes_start: Option<usize> = None;
        let mut cursor = node.walk();
        let children: Vec<Node<'_>> = node.children(&mut cursor).collect();
        for child in children {
            match child.kind() {
                "attributes" if Some(child) != leading => {
                    test_only_attributes_start = self.test_only_start_row(child);
                }
                "attributes" => {}
                "inner_attribute_item" => {
                    if let AttributeMeaning::TestOnly =
                        attribute_meaning(child, self.source, self.test_attributes)
                    {
                        self.marks.mark(node, RowMark::Test);
                    }
                }
                _ if is_comment(child) => {}
                _ => {
                    if let Some(start_row) = test_only_attributes_start.take() {
                        self.marks.mark_from(start_row, child, RowMark::Test);
                    }
                }
            }
            self.visit(child);
        }
    }

    fn test_only_start_row(&self, attributes: Node<'_>) -> Option<usize> {
        test_only_attributes_start_row(attributes, self.source, self.test_attributes)
    }
}
