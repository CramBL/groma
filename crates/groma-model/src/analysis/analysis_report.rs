use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use super::FileAnalysis;
use crate::RevisionRange;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalysisReport {
    pub generated_at: Timestamp,
    pub range: RevisionRange,
    pub files: Vec<FileAnalysis>,
}
