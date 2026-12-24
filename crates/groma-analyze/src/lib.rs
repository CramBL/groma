mod language;
mod lines;
mod path_classification;
mod pipeline;

pub use pipeline::{
    AnalyzeRevisionRangeError, CreateRevisionRangeAnalyzerError, RevisionRangeAnalyzer,
};
