use serde::{Deserialize, Serialize};

use crate::LabelName;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewMetadata {
    pub body: String,
    pub labels: Vec<LabelName>,
}
