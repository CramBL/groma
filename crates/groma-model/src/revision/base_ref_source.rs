use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BaseRefSource {
    Explicit,
    GhStackMetadata,
    GhMergeBaseConfig,
    DefaultBranch,
    PullRequest,
}
