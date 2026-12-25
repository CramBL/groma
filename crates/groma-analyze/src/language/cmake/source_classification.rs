use er::ErResult;
use tree_sitter::Node;

use crate::language::parser::{ParseSourceError, parse_source};
use crate::lines::{ClassifiedSource, RowMark, SourceMarks};

struct SourceWalk {
    marks: SourceMarks,
}

pub(super) fn classify_cmake_source(source: &[u8]) -> ErResult<ClassifiedSource, ParseSourceError> {
    let tree = parse_source(&tree_sitter_cmake::LANGUAGE.into(), source)?;
    let mut walk = SourceWalk {
        marks: SourceMarks::new(source),
    };
    walk.visit(tree.root_node());
    Ok(walk.marks.finish())
}

impl SourceWalk {
    fn visit(&mut self, node: Node<'_>) {
        self.marks.note_syntax_error(node);
        match node.kind() {
            "line_comment" | "bracket_comment" => return,
            "quoted_argument" | "bracket_argument" => {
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
