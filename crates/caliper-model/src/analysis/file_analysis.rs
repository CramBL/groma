use serde::{Deserialize, Serialize};

use super::LineCounts;
use crate::{FileChange, RevisionSide};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileAnalysis {
    pub change: FileChange,
    pub path_category: PathCategory,
    pub areas: Vec<Area>,
    pub excluded_from_size: bool,
    pub content: AnalyzedContent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PathCategory {
    Source,
    Test,
    Documentation,
    Ci,
    Example,
    Bench,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Area {
    Crate { crate_name: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AnalyzedContent {
    Binary,
    Text {
        analyzer: String,
        line_counts: LineCounts,
        parse_notices: Vec<ParseNotice>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParseNotice {
    pub side: RevisionSide,
    pub message: String,
}
