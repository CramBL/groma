use serde::{Deserialize, Serialize};

use super::{RepositoryPath, ReviewNumber};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewTarget {
    pub repository: RepositoryPath,
    pub number: ReviewNumber,
}
