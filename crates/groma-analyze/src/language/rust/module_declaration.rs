use er::{Er, ErContextExt as _, ErResult};
use groma_model::AttributePath;
use tree_sitter::Node;

use super::rust_language::parse_rust;
use super::test_attribute::{
    AttributeMeaning, attribute_meaning, leading_attributes, test_only_attributes_start_row,
};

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

#[derive(Er)]
pub(crate) struct ParseModuleDeclarationsError;

impl ModuleDeclarations {
    pub(crate) fn parse(
        source: &[u8],
        test_attributes: &[AttributePath],
    ) -> ErResult<Self, ParseModuleDeclarationsError> {
        let tree = parse_rust(source).er(())?;
        let mut declarations = Vec::new();
        collect(
            tree.root_node(),
            source,
            test_attributes,
            false,
            &mut declarations,
        );
        Ok(Self { declarations })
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
    let mut cursor = node.walk();
    let children: Vec<Node<'_>> = node.children(&mut cursor).collect();
    let test_only = inherited_test_only
        || leading_attributes(node)
            .and_then(|attributes| {
                test_only_attributes_start_row(attributes, source, test_attributes)
            })
            .is_some()
        || children.iter().any(|child| {
            child.kind() == "inner_attribute_item"
                && matches!(
                    attribute_meaning(*child, source, test_attributes),
                    AttributeMeaning::TestOnly
                )
        });
    if node.kind() == "mod_item"
        && node.child_by_field_name("body").is_none()
        && let Some(name) = node
            .child_by_field_name("name")
            .and_then(|name| name.utf8_text(source).ok())
    {
        declarations.push(ModuleDeclaration {
            name: name.to_owned(),
            test_only,
        });
    }
    for child in children {
        collect(child, source, test_attributes, test_only, declarations);
    }
}
