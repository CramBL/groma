use serde::{Deserialize, Serialize};

use super::{HexColor, LabelName};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LabelDefinition {
    pub name: LabelName,
    pub color: Option<HexColor>,
    pub description: Option<String>,
}
