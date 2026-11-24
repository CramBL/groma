use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use super::{AnalyzedContent, FileAnalysis, LineCounts};
use crate::RevisionRange;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalysisReport {
    pub generated_at: Timestamp,
    pub range: RevisionRange,
    pub files: Vec<FileAnalysis>,
}

impl AnalysisReport {
    #[must_use]
    pub fn line_totals_counted_for_size(&self) -> LineCounts {
        let Self {
            generated_at: _,
            range: _,
            files,
        } = self;
        files
            .iter()
            .filter(|file| !file.excluded_from_size)
            .filter_map(|file| match &file.content {
                AnalyzedContent::Binary => None,
                AnalyzedContent::Text {
                    analyzer: _,
                    line_counts,
                    parse_notices: _,
                } => Some(*line_counts),
            })
            .fold(LineCounts::default(), |total, line_counts| {
                total + line_counts
            })
    }
}
