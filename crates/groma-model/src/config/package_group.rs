use serde::Deserialize;

use crate::{HexColor, LabelDefinition, LabelName};

/// A label that stands for several packages of one language.
///
/// A package in a group is labeled by the group instead of by its own name, so a large workspace
/// can keep its labels readable. A package may belong to several groups, and gets the label of
/// every one of them.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageGroup {
    /// The label groma adds when any member has changes.
    pub label: LabelName,
    /// The names of the packages in the group, as their manifests declare them.
    pub members: Vec<String>,
    #[serde(default)]
    pub color: Option<HexColor>,
    #[serde(default)]
    pub description: Option<String>,
}

impl PackageGroup {
    /// Whether the package of that name belongs to the group.
    #[must_use]
    pub fn contains(&self, package_name: &str) -> bool {
        self.members.iter().any(|member| member == package_name)
    }

    /// The label as groma creates it on the forge.
    #[must_use]
    pub fn label_definition(&self) -> LabelDefinition {
        LabelDefinition {
            name: self.label.clone(),
            color: self.color.clone(),
            description: self.description.clone(),
        }
    }
}
