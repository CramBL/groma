use camino::Utf8Path;
use er::ErResult;
use tree_sitter::Node;

use crate::language::parser::{ParseSourceError, parse_source};
use crate::lines::{ClassifiedSource, RowMark, SourceMarks};

struct SourceWalk {
    marks: SourceMarks,
}

pub(super) fn classify_css_source(
    path: &Utf8Path,
    source: &[u8],
) -> ErResult<ClassifiedSource, ParseSourceError> {
    let grammar = grammar_for_path(path);
    let tree = parse_source(&grammar, source)?;
    let mut walk = SourceWalk {
        marks: SourceMarks::new(source),
    };
    walk.visit(tree.root_node());
    Ok(walk.marks.finish())
}

fn grammar_for_path(path: &Utf8Path) -> tree_sitter::Language {
    match path.extension() {
        Some("scss") => tree_sitter_scss_modern::LANGUAGE.into(),
        _ => tree_sitter_css::LANGUAGE.into(),
    }
}

impl SourceWalk {
    fn visit(&mut self, node: Node<'_>) {
        self.marks.note_syntax_error(node);
        match node.kind() {
            "comment" | "single_line_comment" | "js_comment" => return,
            "string_value" => {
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
