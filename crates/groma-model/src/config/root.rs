use std::collections::BTreeSet;

use er::{Er, ErContextExt as _, ErResult, er_all, er_bail};
use serde::Deserialize;

use super::{
    CompositionRule, MissingTestsRule, PathPatterns, PublishConfig, PythonConfig, RulesConfig,
    RustConfig, SchemaVersion, SizeRule, WorkspaceConfig,
};
use crate::{LabelDefinition, LabelName};

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub schema_version: SchemaVersion,
    #[serde(default)]
    pub workspace: WorkspaceConfig,
    #[serde(default)]
    pub paths: PathPatterns,
    #[serde(default)]
    pub rust: RustConfig,
    #[serde(default)]
    pub python: PythonConfig,
    #[serde(default)]
    pub rules: RulesConfig,
    #[serde(default)]
    pub publish: PublishConfig,
}

#[derive(Er)]
pub struct ParseConfigError;

#[derive(Er)]
pub struct DuplicateManagedLabelError {
    pub label: LabelName,
}

#[derive(Er)]
struct CommentBudgetError {
    marker_bytes: usize,
    max_comment_bytes: usize,
}

#[derive(Er)]
struct ManagedOptOutError {
    label: LabelName,
}

impl Config {
    pub fn from_toml_str(toml_text: &str) -> ErResult<Self, ParseConfigError> {
        let error_context = || ParseConfigError;
        let config: Self = toml::from_str(toml_text).er(error_context)?;

        er_all!(
            error_context,
            [
                config.ensure_managed_labels_are_unique(),
                config.ensure_marker_fits(),
                config.ensure_missing_tests_label_is_not_an_opt_out(),
            ]
        )?;

        Ok(config)
    }

    #[must_use]
    pub fn static_managed_labels(&self) -> Vec<LabelDefinition> {
        let Self {
            rules:
                RulesConfig {
                    size,
                    composition,
                    missing_tests,
                },
            schema_version: _,
            workspace: _,
            paths: _,
            rust: _,
            python: _,
            publish: _,
        } = self;
        let unstyled = |name: &LabelName| LabelDefinition {
            name: name.clone(),
            color: None,
            description: None,
        };
        let mut labels = Vec::new();

        let SizeRule {
            enabled,
            multipliers: _,
            thresholds,
        } = size;
        if *enabled {
            labels.extend(thresholds.labels().cloned());
        }

        let CompositionRule {
            enabled,
            docs_only_label,
            tests_only_label,
            ci_only_label,
            tooling_only_label,
        } = composition;
        if *enabled {
            labels.extend(
                [
                    docs_only_label,
                    tests_only_label,
                    ci_only_label,
                    tooling_only_label,
                ]
                .map(unstyled),
            );
        }

        let MissingTestsRule {
            enabled,
            min_prod_lines: _,
            label,
            opt_out_labels: _,
            opt_out_body_markers: _,
            severity: _,
        } = missing_tests;
        if *enabled {
            labels.push(unstyled(label));
        }
        labels
    }

    fn ensure_managed_labels_are_unique(&self) -> ErResult<(), DuplicateManagedLabelError> {
        let mut seen = BTreeSet::new();
        for LabelDefinition {
            name,
            color: _,
            description: _,
        } in self.static_managed_labels()
        {
            if seen.contains(&name) {
                er_bail!(name);
            }
            seen.insert(name);
        }
        Ok(())
    }

    fn ensure_marker_fits(&self) -> ErResult<(), CommentBudgetError> {
        let marker_bytes = self.publish.comment_marker.as_str().len();
        let max_comment_bytes = self.publish.max_comment_bytes.get();

        if marker_bytes > max_comment_bytes {
            er_bail!((marker_bytes, max_comment_bytes));
        }

        Ok(())
    }

    fn ensure_missing_tests_label_is_not_an_opt_out(&self) -> ErResult<(), ManagedOptOutError> {
        let rule = &self.rules.missing_tests;
        if rule.enabled && rule.opt_out_labels.contains(&rule.label) {
            er_bail!(rule.label.clone());
        }

        Ok(())
    }
}
