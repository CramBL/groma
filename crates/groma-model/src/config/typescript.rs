use serde::Deserialize;

use super::PackageGroup;
use crate::{HexColor, LabelPrefix};

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TypeScriptConfig {
    /// Whether test files, test directories and test runner configs are recognized by TypeScript
    /// and JavaScript conventions, on top of `paths.tests`.
    pub detect_tests: bool,
    /// Whether each package with a named `package.json` gets its own label and table row.
    pub discover_packages: bool,
    pub package_label_prefix: LabelPrefix,
    pub package_label_color: Option<HexColor>,
    /// Labels that stand for several packages, each with the packages it covers.
    pub groups: Vec<PackageGroup>,
}

impl Default for TypeScriptConfig {
    fn default() -> Self {
        Self {
            detect_tests: true,
            discover_packages: true,
            package_label_prefix: LabelPrefix::built_in("ts:"),
            package_label_color: Some(HexColor::built_in("3178c6")),
            groups: Vec::new(),
        }
    }
}
