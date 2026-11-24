use caliper_model::{Config, HexColor, LabelDefinition, LabelName, LabelPrefix, WorkspaceConfig};

use crate::crate_labels::{crate_label_definition, crate_name_of_label};

pub(super) struct ManagedLabels {
    static_labels: Vec<LabelDefinition>,
    crate_labels: Option<CrateLabels>,
}

struct CrateLabels {
    prefix: LabelPrefix,
    color: Option<HexColor>,
}

impl ManagedLabels {
    pub(super) fn from_trusted_config(trusted_config: &Config) -> Self {
        let Config {
            schema_version: _,
            workspace:
                WorkspaceConfig {
                    auto_discover_cargo,
                    crate_label_prefix,
                    crate_label_color,
                },
            paths: _,
            rust: _,
            rules: _,
            publish: _,
        } = trusted_config;
        Self {
            static_labels: trusted_config.static_managed_labels(),
            crate_labels: auto_discover_cargo.then(|| CrateLabels {
                prefix: crate_label_prefix.clone(),
                color: crate_label_color.clone(),
            }),
        }
    }

    pub(super) fn is_managed(&self, label: &LabelName) -> bool {
        self.trusted_definition(label).is_some()
    }

    pub(super) fn trusted_definition(&self, label: &LabelName) -> Option<LabelDefinition> {
        if let Some(static_label) = self.static_labels.iter().find(
            |LabelDefinition {
                 name,
                 color: _,
                 description: _,
             }| name == label,
        ) {
            return Some(static_label.clone());
        }
        let CrateLabels { prefix, color } = self.crate_labels.as_ref()?;
        let crate_name = crate_name_of_label(prefix, label)?;
        crate_label_definition(prefix, color.as_ref(), crate_name).ok()
    }
}
