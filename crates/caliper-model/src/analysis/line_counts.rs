use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineKind {
    Production,
    Test,
    Documentation,
    CommentOrBlank,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineDelta {
    pub added: u32,
    pub deleted: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineCounts {
    pub production: LineDelta,
    pub test: LineDelta,
    pub documentation: LineDelta,
    pub comment_or_blank: LineDelta,
}
