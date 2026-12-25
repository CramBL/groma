use serde::Deserialize;

use super::PackageGroup;
use crate::{HexColor, LabelPrefix};

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CConfig {
    /// Whether each `CMake` project declaring C gets its own label and table row.
    pub discover_packages: bool,
    pub package_label_prefix: LabelPrefix,
    pub package_label_color: Option<HexColor>,
    /// Labels that stand for several C packages, each with the packages it covers.
    pub groups: Vec<PackageGroup>,
}

impl Default for CConfig {
    fn default() -> Self {
        Self {
            discover_packages: true,
            package_label_prefix: LabelPrefix::built_in("c:"),
            package_label_color: Some(HexColor::built_in("555555")),
            groups: Vec::new(),
        }
    }
}
