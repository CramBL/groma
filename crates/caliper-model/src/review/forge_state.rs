use serde::{Deserialize, Serialize};

use crate::{CommentId, LabelName, RevisionId};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgeState {
    pub base_reference: String,
    pub head_revision: RevisionId,
    pub review_labels: Vec<LabelName>,
    pub repository_labels: Vec<LabelName>,
    pub sticky_comment: Option<ExistingComment>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExistingComment {
    pub id: CommentId,
    pub body: String,
}
