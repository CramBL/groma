use groma_model::{Config, LabelDefinition, LabelName, LabelPrefix, PackageLanguage};

use crate::package_labels::is_package_label;

pub(super) struct ManagedLabels {
    static_label_names: Vec<LabelName>,
    package_label_prefixes: Vec<LabelPrefix>,
}

impl ManagedLabels {
    pub(super) fn from_trusted_config(trusted_config: &Config) -> Self {
        Self {
            static_label_names: trusted_config
                .static_managed_labels()
                .into_iter()
                .map(
                    |LabelDefinition {
                         name,
                         color: _,
                         description: _,
                     }| name,
                )
                .collect(),
            package_label_prefixes: PackageLanguage::ALL
                .into_iter()
                .map(|language| trusted_config.package_labels(language))
                .filter(|package_labels| package_labels.enabled)
                .map(|package_labels| package_labels.prefix.clone())
                .collect(),
        }
    }

    pub(super) fn is_managed(&self, label: &LabelName) -> bool {
        self.static_label_names.contains(label)
            || self
                .package_label_prefixes
                .iter()
                .any(|prefix| is_package_label(prefix, label))
    }
}
