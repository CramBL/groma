use serde::{Deserialize, Serialize};

use crate::{LabelDefinition, LabelName};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishPlan {
    pub labels: LabelPlan,
    pub comment: CommentPlan,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LabelPlan {
    pub to_bootstrap: Vec<LabelDefinition>,
    pub to_add: Vec<LabelName>,
    pub to_remove: Vec<LabelName>,
    pub kept_managed: Vec<LabelName>,
    pub untouched_manual: Vec<LabelName>,
    pub rejected_by_allowlist: Vec<LabelName>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommentPlan {
    pub action: CommentAction,
    pub body: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CommentAction {
    Create,
    Update { comment_id: CommentId },
    NoOp { comment_id: CommentId },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CommentId(pub u64);
