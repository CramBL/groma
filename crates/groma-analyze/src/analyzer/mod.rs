mod analyzer_registry;
mod fallback_path_analyzer;
mod file_analyzer;
mod rust;
mod source_lines;

pub use analyzer_registry::AnalyzerRegistry;
pub use fallback_path_analyzer::FallbackPathAnalyzer;
pub use file_analyzer::{FileAnalyzer, LineClassification, LineClassificationInput, ModuleGates};
pub(crate) use rust::ModuleDeclarations;
pub use rust::RustTreeSitterAnalyzer;
pub use source_lines::SourceLines;
