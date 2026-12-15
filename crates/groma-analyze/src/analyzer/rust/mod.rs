mod module_declaration;
mod parser;
mod rust_tree_sitter_analyzer;
mod source_classification;
mod test_attribute;

pub(crate) use module_declaration::ModuleDeclarations;
pub use rust_tree_sitter_analyzer::RustTreeSitterAnalyzer;
