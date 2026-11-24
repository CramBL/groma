use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};

use crate::LabelName;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewMetadata {
    pub body: String,
    pub labels: Vec<LabelName>,
    pub stack: Option<ReviewStack>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewStack {
    pub position: NonZeroU32,
    pub size: NonZeroU32,
    pub parent_reference: String,
    pub trunk_reference: String,
}
