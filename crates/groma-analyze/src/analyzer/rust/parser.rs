use er::{Er, ErContextExt as _, ErResult};
use tree_sitter::{Parser, Tree};

#[derive(Er)]
pub(super) enum ParseRustError {
    LoadGrammar,
    NoTree,
}

/// A file with syntax errors still gets a tree.
pub(super) fn parse_rust(source: &[u8]) -> ErResult<Tree, ParseRustError> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_rust_orchard::LANGUAGE.into())
        .er(ParseRustError::load_grammar)?;
    parser.parse(source, None).er(ParseRustError::no_tree)
}
