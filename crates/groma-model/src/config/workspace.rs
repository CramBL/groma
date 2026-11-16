use serde::Deserialize;

use crate::{HexColor, LabelPrefix};

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WorkspaceConfig {
    pub auto_discover_cargo: bool,
    pub crate_label_prefix: LabelPrefix,
    pub crate_label_color: Option<HexColor>,
}

impl Default for WorkspaceConfig {
    fn default() -> Self {
        Self {
            auto_discover_cargo: true,
            crate_label_prefix: LabelPrefix::built_in("crate:"),
            crate_label_color: Some(HexColor::built_in("1d76db")),
        }
    }
}
