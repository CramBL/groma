use serde::{Deserialize, Serialize};

use super::{BaseRefSource, RevisionId};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedRevision {
    pub reference: String,
    pub id: RevisionId,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevisionRange {
    pub base_source: BaseRefSource,
    pub merge_base: ResolvedRevision,
    pub head: ResolvedRevision,
}
