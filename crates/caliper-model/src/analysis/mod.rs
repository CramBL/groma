mod analysis_report;
mod file_analysis;
mod line_counts;

pub use analysis_report::AnalysisReport;
pub use file_analysis::{AnalyzedContent, Area, FileAnalysis, ParseNotice, PathCategory};
pub use line_counts::{LineCounts, LineDelta, LineKind};
