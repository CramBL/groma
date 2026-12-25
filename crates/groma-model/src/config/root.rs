use std::collections::BTreeSet;

use er::{Er, ErContextExt as _, ErResult, er_all, er_bail};
use serde::Deserialize;

use super::{
    CConfig, CompositionRule, CppConfig, MissingTestsRule, PackageGroup, PathPatterns,
    PublishConfig, PythonConfig, RulesConfig, RustConfig, SchemaVersion, SizeRule,
    TypeScriptConfig, WorkspaceConfig,
};
use crate::{LabelDefinition, LabelName, PackageLanguage};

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
    pub typescript: TypeScriptConfig,
    #[serde(default)]
    pub c: CConfig,
    #[serde(default)]
    pub cpp: CppConfig,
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

#[derive(Er)]
struct DuplicateGroupLabelError {
    label: LabelName,
}

#[derive(Er)]
struct GroupLabelConflictError {
    label: LabelName,
    msg: &'static str,
}

#[derive(Er)]
struct InvalidGroupMembersError {
    label: LabelName,
    msg: &'static str,
}

#[derive(Er)]
struct GroupsWithoutDiscoveryError {
    language: PackageLanguage,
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
                config.ensure_group_labels_are_unique(),
                config.ensure_group_labels_are_no_managed_labels(),
                config.ensure_groups_have_named_members(),
                config.ensure_groups_have_discovered_packages(),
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
            typescript: _,
            c: _,
            cpp: _,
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
            docs_only_includes: _,
            tests_only_includes: _,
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
            satisfied_by: _,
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

    /// The groups of every language, which share one namespace of labels.
    fn all_groups(&self) -> impl Iterator<Item = &PackageGroup> {
        PackageLanguage::ALL
            .into_iter()
            .flat_map(|language| self.package_groups(language).iter())
    }

    /// Two groups with one label would add it twice and fold two sets of members into one row.
    fn ensure_group_labels_are_unique(&self) -> ErResult<(), DuplicateGroupLabelError> {
        let mut seen = BTreeSet::new();
        for group in self.all_groups() {
            if !seen.insert(group.label.clone()) {
                er_bail!(group.label.clone());
            }
        }

        Ok(())
    }

    /// A group label that a rule also manages would be added and removed for two reasons at once.
    fn ensure_group_labels_are_no_managed_labels(&self) -> ErResult<(), GroupLabelConflictError> {
        let managed: BTreeSet<LabelName> = self
            .static_managed_labels()
            .into_iter()
            .map(
                |LabelDefinition {
                     name,
                     color: _,
                     description: _,
                 }| name,
            )
            .collect();
        for group in self.all_groups() {
            if managed.contains(&group.label) {
                er_bail!((
                    group.label.clone(),
                    "a group label must not be one of the labels the rules manage"
                ));
            }
        }

        Ok(())
    }

    /// A group without members can never match a package, which hides a mistake until it matters.
    fn ensure_groups_have_named_members(&self) -> ErResult<(), InvalidGroupMembersError> {
        for group in self.all_groups() {
            if group.members.is_empty() {
                er_bail!((group.label.clone(), "list at least one package name"));
            }
            if group.members.iter().any(|member| member.trim().is_empty()) {
                er_bail!((group.label.clone(), "package names must not be blank"));
            }
        }

        Ok(())
    }

    /// Groups label the packages groma discovers, so they do nothing while discovery is off.
    fn ensure_groups_have_discovered_packages(&self) -> ErResult<(), GroupsWithoutDiscoveryError> {
        for language in PackageLanguage::ALL {
            if !self.package_groups(language).is_empty() && !self.package_labels(language).enabled {
                er_bail!(language);
            }
        }

        Ok(())
    }
}
