mod analyzer;
mod areas;
mod path_classification;
mod pipeline;

pub(crate) use analyzer::ModuleDeclarations;
pub use analyzer::{
    AnalyzerRegistry, FallbackPathAnalyzer, FileAnalyzer, LineClassification,
    LineClassificationInput, ModuleGates, RustTreeSitterAnalyzer, SourceLines,
};
pub use areas::{CargoCrateAreas, CrateFile, CrateTarget, ResolveCrateAreaError};
pub use path_classification::{CompilePathPatternsError, PathClassifier};
pub use pipeline::{
    AnalyzeRevisionRangeError, CreateRevisionRangeAnalyzerError, RevisionRangeAnalyzer,
};
