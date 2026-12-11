use groma_model::AttributePath;
use tree_sitter::{Node, Parser};

use super::test_attribute::{AttributeMeaning, attribute_meaning};

/// The bodyless `mod name;` declarations of one Rust source file.
#[derive(Clone, Debug, Default)]
pub(crate) struct ModuleDeclarations {
    declarations: Vec<ModuleDeclaration>,
}

#[derive(Clone, Debug)]
struct ModuleDeclaration {
    name: String,
    test_only: bool,
}

impl ModuleDeclarations {
    pub(crate) fn parse(source: &[u8], test_attributes: &[AttributePath]) -> Option<Self> {
        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_rust::LANGUAGE.into())
            .ok()?;
        let tree = parser.parse(source, None)?;
        let mut declarations = Vec::new();
        collect(
            tree.root_node(),
            source,
            test_attributes,
            false,
            &mut declarations,
        );
        Some(Self { declarations })
    }

    /// Whether the file declares `module_name` without a body, and whether that declaration
    /// only compiles under `cfg(test)`.
    pub(crate) fn test_only(&self, module_name: &str) -> Option<bool> {
        self.declarations
            .iter()
            .find(|declaration| declaration.name == module_name)
            .map(|declaration| declaration.test_only)
    }
}

fn collect(
    node: Node<'_>,
    source: &[u8],
    test_attributes: &[AttributePath],
    inherited_test_only: bool,
    declarations: &mut Vec<ModuleDeclaration>,
) {
    let mut node_test_only = inherited_test_only;
    let mut attribute_run_test_only = false;
    let mut cursor = node.walk();
    let children: Vec<Node<'_>> = node.children(&mut cursor).collect();
    for child in children {
        match child.kind() {
            "attribute_item" => {
                attribute_run_test_only |= matches!(
                    attribute_meaning(child, source, test_attributes),
                    AttributeMeaning::TestOnly
                );
            }
            "inner_attribute_item" => {
                node_test_only |= matches!(
                    attribute_meaning(child, source, test_attributes),
                    AttributeMeaning::TestOnly
                );
            }
            "line_comment" | "block_comment" => {}
            _ => {
                let test_only = node_test_only || attribute_run_test_only;
                attribute_run_test_only = false;
                if child.kind() == "mod_item"
                    && child.child_by_field_name("body").is_none()
                    && let Some(name) = child
                        .child_by_field_name("name")
                        .and_then(|name| name.utf8_text(source).ok())
                {
                    declarations.push(ModuleDeclaration {
                        name: name.to_owned(),
                        test_only,
                    });
                }
                collect(child, source, test_attributes, test_only, declarations);
            }
        }
    }
}
