use serde::{Deserialize, Serialize};

use super::ReviewMetadata;
use crate::RevisionId;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgeReview {
    pub base_reference: String,
    pub head_revision: RevisionId,
    pub metadata: ReviewMetadata,
}
