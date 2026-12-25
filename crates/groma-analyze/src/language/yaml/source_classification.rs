use er::ErResult;
use tree_sitter::Node;

use crate::language::parser::{ParseSourceError, parse_source};
use crate::lines::{ClassifiedSource, RowMark, SourceMarks};

struct SourceWalk<'source> {
    source: &'source [u8],
    marks: SourceMarks,
}

pub(super) fn classify_yaml_source(source: &[u8]) -> ErResult<ClassifiedSource, ParseSourceError> {
    let tree = parse_source(&tree_sitter_yaml::LANGUAGE.into(), source)?;
    let mut walk = SourceWalk {
        source,
        marks: SourceMarks::new(source),
    };
    walk.visit(tree.root_node());
    Ok(walk.marks.finish())
}

impl SourceWalk<'_> {
    fn visit(&mut self, node: Node<'_>) {
        self.marks.note_syntax_error(node);
        match node.kind() {
            "comment" => return,
            // Multiline YAML scalars can contain `#` characters and trailing newlines;
            // mark every row with non-whitespace content as code.
            "block_scalar" | "double_quote_scalar" | "single_quote_scalar" | "plain_scalar" => {
                if let Some(bytes) = self.source.get(node.byte_range()) {
                    let start_row = node.start_position().row;
                    for (offset, line) in bytes.split(|byte| *byte == b'\n').enumerate() {
                        if line.iter().any(|byte| !byte.is_ascii_whitespace()) {
                            self.marks.mark_row(start_row + offset, RowMark::Code);
                        }
                    }
                }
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
        let mut cursor = node.walk();
        let children: Vec<Node<'_>> = node.children(&mut cursor).collect();
        for child in children {
            self.visit(child);
        }
    }
}
