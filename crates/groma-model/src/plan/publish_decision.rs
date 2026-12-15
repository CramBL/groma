use serde::{Deserialize, Serialize};

use super::PublishPlan;
use crate::{RevisionId, RevisionRange};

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

impl StaleAnalysis {
    #[must_use]
    pub fn detect(
        analyzed_range: &RevisionRange,
        current_base_reference: &str,
        current_head_revision: &RevisionId,
    ) -> Option<Self> {
        let analyzed_base_reference = &analyzed_range.merge_base.reference;
        let analyzed_head_revision = &analyzed_range.head.id;
        if analyzed_base_reference == current_base_reference
            && analyzed_head_revision == current_head_revision
        {
            return None;
        }
        Some(Self {
            analyzed_base_reference: analyzed_base_reference.clone(),
            current_base_reference: current_base_reference.to_owned(),
            analyzed_head_revision: analyzed_head_revision.clone(),
            current_head_revision: current_head_revision.clone(),
        })
    }
}
