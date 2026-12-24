use er::ErResult;
use tree_sitter::Node;

use crate::language::parser::{ParseSourceError, parse_source};
use crate::lines::{ClassifiedSource, RowMark, SourceMarks};

struct SourceWalk<'source> {
    source: &'source [u8],
    marks: SourceMarks,
}

pub(super) fn classify_python_source(
    source: &[u8],
) -> ErResult<ClassifiedSource, ParseSourceError> {
    let tree = parse_source(&tree_sitter_python::LANGUAGE.into(), source)?;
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
            // A string's text is only partly covered by its child nodes, so it is marked whole.
            "string" => {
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

        let docstring = self.find_docstring(node);
        let mut cursor = node.walk();
        let children: Vec<Node<'_>> = node.children(&mut cursor).collect();
        for child in children {
            if Some(child) == docstring {
                self.marks.mark(child, RowMark::Documentation);
            } else {
                self.visit(child);
            }
        }
    }

    /// The docstring of the module, class or function that `body` is the body of: a string
    /// literal as its first statement, as PEP 257 defines it.
    fn find_docstring<'tree>(&self, body: Node<'tree>) -> Option<Node<'tree>> {
        let has_docstring = match body.kind() {
            "module" => true,
            "block" => body.parent().is_some_and(|parent| {
                matches!(parent.kind(), "class_definition" | "function_definition")
            }),
            _ => false,
        };
        if !has_docstring {
            return None;
        }
        let mut cursor = body.walk();
        let first_statement = body
            .named_children(&mut cursor)
            .find(|child| child.kind() != "comment")?;
        let is_docstring = first_statement.kind() == "expression_statement"
            && first_statement.named_child_count() == 1
            && first_statement
                .named_child(0)
                .is_some_and(|value| self.is_plain_string(value));
        is_docstring.then_some(first_statement)
    }

    /// Whether a value is a string literal, and not bytes, an f-string or a t-string.
    fn is_plain_string(&self, value: Node<'_>) -> bool {
        let mut cursor = value.walk();
        match value.kind() {
            "string" => value
                .child(0)
                .and_then(|start| start.utf8_text(self.source).ok())
                .is_some_and(|start| !start.contains(['b', 'B', 'f', 'F', 't', 'T'])),
            "concatenated_string" => value
                .named_children(&mut cursor)
                .filter(|part| part.kind() != "comment")
                .all(|part| self.is_plain_string(part)),
            _ => false,
        }
    }
}
