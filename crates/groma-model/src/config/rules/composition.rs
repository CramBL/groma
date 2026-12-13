use serde::Deserialize;

use crate::LabelName;

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CompositionRule {
    pub enabled: bool,
    pub docs_only_label: LabelName,
    pub tests_only_label: LabelName,
    pub ci_only_label: LabelName,
    pub tooling_only_label: LabelName,
}

impl Default for CompositionRule {
    fn default() -> Self {
        Self {
            enabled: true,
            docs_only_label: LabelName::built_in("docs-only"),
            tests_only_label: LabelName::built_in("tests-only"),
            ci_only_label: LabelName::built_in("ci-only"),
            tooling_only_label: LabelName::built_in("tooling-only"),
        }
    }
}
