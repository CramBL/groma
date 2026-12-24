use er::{Er, ErContextExt as _, ErResult};
use tree_sitter::{Parser, Tree};

#[derive(Er)]
pub(crate) enum ParseSourceError {
    LoadGrammar,
    NoTree,
}

/// A file with syntax errors still gets a tree.
pub(super) fn parse_source(
    grammar: &tree_sitter::Language,
    source: &[u8],
) -> ErResult<Tree, ParseSourceError> {
    let mut parser = Parser::new();
    parser
        .set_language(grammar)
        .er(ParseSourceError::load_grammar)?;
    parser.parse(source, None).er(ParseSourceError::no_tree)
}
