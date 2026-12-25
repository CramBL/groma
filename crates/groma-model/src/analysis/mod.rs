mod analysis_report;
mod change_line_counts;
mod file_analysis;
mod line_counts;

pub use analysis_report::AnalysisReport;
pub use change_line_counts::{ChangeLineCounts, TableRowCounts};
pub use file_analysis::{
    AnalyzedContent, Area, FileAnalysis, PackageLanguage, ParseNotice, PathCategory,
};
pub use line_counts::{LineCounts, LineDelta, LineKind};
