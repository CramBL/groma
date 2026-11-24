use serde::{Deserialize, Serialize};

use super::PublishPlan;
use crate::RevisionId;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PublishDecision {
    Apply { plan: PublishPlan },
    SkipStale { staleness: StaleAnalysis },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StaleAnalysis {
    pub analyzed_base_reference: String,
    pub current_base_reference: String,
    pub analyzed_head_revision: RevisionId,
    pub current_head_revision: RevisionId,
}
