use er::ErResult;
use tree_sitter::Node;

use crate::language::doxygen::is_doxygen_comment;
use crate::language::parser::{ParseSourceError, parse_source};
use crate::lines::{ClassifiedSource, RowMark, SourceMarks};

struct SourceWalk<'source> {
    source: &'source [u8],
    marks: SourceMarks,
}

pub(super) fn classify_cpp_source(source: &[u8]) -> ErResult<ClassifiedSource, ParseSourceError> {
    let tree = parse_source(&tree_sitter_cpp::LANGUAGE.into(), source)?;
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
            "comment" => {
                if is_doxygen_comment(node, self.source) {
                    self.marks.mark(node, RowMark::Documentation);
                }
                return;
            }
            "string_literal" | "raw_string_literal" | "char_literal" | "system_lib_string" => {
                self.marks.mark(node, RowMark::Code);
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
