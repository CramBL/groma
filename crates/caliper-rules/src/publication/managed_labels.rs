use caliper_model::{Config, LabelDefinition, LabelName, LabelPrefix, WorkspaceConfig};

use crate::crate_labels::crate_name_of_label;

pub(super) struct ManagedLabels {
    static_label_names: Vec<LabelName>,
    crate_label_prefix: Option<LabelPrefix>,
}

impl ManagedLabels {
    pub(super) fn from_trusted_config(trusted_config: &Config) -> Self {
        let Config {
            schema_version: _,
            workspace:
                WorkspaceConfig {
                    auto_discover_cargo,
                    crate_label_prefix,
                    crate_label_color: _,
                },
            paths: _,
            rust: _,
            rules: _,
            publish: _,
        } = trusted_config;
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
            crate_label_prefix: auto_discover_cargo.then(|| crate_label_prefix.clone()),
        }
    }

    pub(super) fn is_managed(&self, label: &LabelName) -> bool {
        self.static_label_names.contains(label)
            || self
                .crate_label_prefix
                .as_ref()
                .is_some_and(|prefix| crate_name_of_label(prefix, label).is_some())
    }
}
