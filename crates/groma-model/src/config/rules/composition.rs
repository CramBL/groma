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
    /// Extra categories compatible with `docs-only`.
    pub docs_only_includes: Vec<CompositionTarget>,
    /// Extra categories compatible with `tests-only`.
    pub tests_only_includes: Vec<CompositionTarget>,
}

impl Default for CompositionRule {
    fn default() -> Self {
        Self {
            enabled: true,
            docs_only_label: LabelName::built_in("docs-only"),
            tests_only_label: LabelName::built_in("tests-only"),
            ci_only_label: LabelName::built_in("ci-only"),
            tooling_only_label: LabelName::built_in("tooling-only"),
            docs_only_includes: Vec::new(),
            tests_only_includes: Vec::new(),
        }
    }
}

/// Optional file categories that can participate in composition labels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompositionTarget {
    #[serde(alias = "example")]
    Examples,
    #[serde(alias = "bench")]
    Benches,
}
