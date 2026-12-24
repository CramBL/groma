use serde::Deserialize;

use super::PackageGroup;
use crate::{HexColor, LabelPrefix};

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PythonConfig {
    /// Whether test files are recognized by pytest's conventions and configuration, on top of
    /// `paths.tests`.
    pub detect_tests: bool,
    /// Whether each project with a named `pyproject.toml` gets its own label and table row.
    pub discover_packages: bool,
    pub package_label_prefix: LabelPrefix,
    pub package_label_color: Option<HexColor>,
    /// Labels that stand for several projects, each with the projects it covers.
    pub groups: Vec<PackageGroup>,
}

impl Default for PythonConfig {
    fn default() -> Self {
        Self {
            detect_tests: true,
            discover_packages: true,
            package_label_prefix: LabelPrefix::built_in("py:"),
            package_label_color: Some(HexColor::built_in("3572a5")),
            groups: Vec::new(),
        }
    }
}
