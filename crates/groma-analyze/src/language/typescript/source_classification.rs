use camino::Utf8Path;
use er::ErResult;
use tree_sitter::Node;

use crate::language::parser::{ParseSourceError, parse_source};
use crate::lines::{ClassifiedSource, RowMark, SourceMarks};

struct SourceWalk<'source> {
    source: &'source [u8],
    marks: SourceMarks,
}

pub(super) fn classify_typescript_source(
    path: &Utf8Path,
    source: &[u8],
) -> ErResult<ClassifiedSource, ParseSourceError> {
    let grammar = grammar_for_path(path);
    let tree = parse_source(&grammar, source)?;
    let mut walk = SourceWalk {
        source,
        marks: SourceMarks::new(source),
    };
    walk.visit(tree.root_node());
    Ok(walk.marks.finish())
}

fn grammar_for_path(path: &Utf8Path) -> tree_sitter::Language {
    match path.extension() {
        Some("tsx") => tree_sitter_typescript::LANGUAGE_TSX.into(),
        Some("js" | "jsx" | "mjs" | "cjs") => tree_sitter_javascript::LANGUAGE.into(),
        _ => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
    }
}

impl SourceWalk<'_> {
    fn visit(&mut self, node: Node<'_>) {
        self.marks.note_syntax_error(node);
        match node.kind() {
            "comment" => {
                if is_jsdoc_comment(node, self.source) {
                    self.marks.mark(node, RowMark::Documentation);
                }
                return;
            }
            "html_comment" | "hash_bang_line" => return,
            // Strings, template literals and regexes can span lines without leaf nodes covering
            // every row, so mark them whole while still noting any syntax errors inside.
            "string" | "template_string" | "regex" => {
                self.marks.mark(node, RowMark::Code);
                self.note_descendant_syntax_errors(node);
                return;
            }
            // JSX text often includes trailing indentation up to the next tag or comment, so only
            // rows with non-whitespace characters inside the text count as code.
            "jsx_text" => {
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
            // A `{/* ... */}` expression in JSX has no expression child, only comments; skip its
            // surrounding braces so comment-only JSX lines do not count as code.
            "jsx_expression" if is_comment_only_jsx_expression(node) => {
                let mut cursor = node.walk();
                let children: Vec<Node<'_>> = node.named_children(&mut cursor).collect();
                for child in children {
                    self.visit(child);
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

        if node.kind() == "if_statement" && is_vitest_in_source_block(node, self.source) {
            if node.child_by_field_name("alternative").is_none() {
                self.marks.mark(node, RowMark::Test);
            } else if let Some(consequence) = node.child_by_field_name("consequence") {
                self.marks
                    .mark_from(node.start_position().row, consequence, RowMark::Test);
            }
        }

        let mut cursor = node.walk();
        let children: Vec<Node<'_>> = node.children(&mut cursor).collect();
        for child in children {
            self.visit(child);
        }
    }

    fn note_descendant_syntax_errors(&mut self, node: Node<'_>) {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            self.marks.note_syntax_error(child);
            if child.child_count() > 0 {
                self.note_descendant_syntax_errors(child);
            }
        }
    }
}

fn is_comment_only_jsx_expression(node: Node<'_>) -> bool {
    let mut cursor = node.walk();
    let mut saw_comment = false;
    for child in node.named_children(&mut cursor) {
        if child.kind() == "comment" {
            saw_comment = true;
        } else {
            return false;
        }
    }
    saw_comment
}

/// Doc block comments (`/** ... */`) start with `/**` followed by anything other than `*`, so
/// empty `/**/` and decorative `/*** ... ***/` banners stay plain comments.
fn is_jsdoc_comment(node: Node<'_>, source: &[u8]) -> bool {
    let Some(bytes) = source.get(node.byte_range()) else {
        return false;
    };
    bytes.len() >= 5
        && bytes.starts_with(b"/**")
        && bytes.ends_with(b"*/")
        && bytes.get(3) != Some(&b'*')
}

/// Matches Vitest's in-source testing guard `if (import.meta.vitest) { ... }`.
fn is_vitest_in_source_block(if_statement: Node<'_>, source: &[u8]) -> bool {
    let Some(mut condition) = if_statement.child_by_field_name("condition") else {
        return false;
    };
    while condition.kind() == "parenthesized_expression" {
        let Some(inner) = condition.named_child(0) else {
            return false;
        };
        condition = inner;
    }
    if condition.kind() != "member_expression" {
        return false;
    }
    let Some(object) = condition.child_by_field_name("object") else {
        return false;
    };
    let Some(property) = condition.child_by_field_name("property") else {
        return false;
    };
    let is_import_meta = object.kind() == "meta_property"
        && object
            .utf8_text(source)
            .is_ok_and(|text| text.split_whitespace().collect::<String>() == "import.meta");
    let is_vitest = property.utf8_text(source).ok() == Some("vitest");
    is_import_meta && is_vitest
}
