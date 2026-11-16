use serde::{Deserialize, Serialize};

use super::{FileChange, LineNumber};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileDiff {
    pub change: FileChange,
    pub content: DiffContent,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DiffContent {
    Binary,
    Text {
        deleted_base_lines: Vec<LineNumber>,
        added_head_lines: Vec<LineNumber>,
    },
}
