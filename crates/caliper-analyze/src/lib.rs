mod analyzer;
mod areas;
mod path_classification;
mod pipeline;

pub use analyzer::{
    AnalyzerRegistry, FallbackPathAnalyzer, FileAnalyzer, LineClassification,
    LineClassificationInput, RustTreeSitterAnalyzer, SourceLines,
};
pub use areas::{CargoCrateAreas, ResolveCrateAreaError};
pub use path_classification::{CompilePathPatternsError, PathClassifier};
pub use pipeline::{
    AnalyzeRevisionRangeError, CreateRevisionRangeAnalyzerError, RevisionRangeAnalyzer,
};
