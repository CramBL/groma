use super::{
    CConfig, Config, CppConfig, PackageGroup, PythonConfig, TypeScriptConfig, WorkspaceConfig,
};
use crate::{Area, HexColor, LabelPrefix, PackageLanguage};

/// How the packages of one language are labeled.
#[derive(Clone, Copy, Debug)]
pub struct PackageLabels<'config> {
    /// Whether packages of this language are discovered and get labels.
    pub enabled: bool,
    pub prefix: &'config LabelPrefix,
    pub color: Option<&'config HexColor>,
}

/// What one package area is labeled by: every group that lists it, or its own package label when
/// no group does.
#[derive(Clone, Copy, Debug)]
pub enum AreaLabel<'config> {
    Group {
        language: PackageLanguage,
        group: &'config PackageGroup,
    },
    Package {
        language: PackageLanguage,
        labels: PackageLabels<'config>,
        name: &'config str,
    },
}

impl AreaLabel<'_> {
    /// The language whose packages the label stands for.
    #[must_use]
    pub fn language(&self) -> PackageLanguage {
        match self {
            Self::Group { language, group: _ }
            | Self::Package {
                language,
                labels: _,
                name: _,
            } => *language,
        }
    }

    /// The name reports show for the area, which is also the name of its label.
    #[must_use]
    pub fn name(&self) -> String {
        match self {
            Self::Group { language: _, group } => group.label.to_string(),
            Self::Package {
                language: _,
                labels,
                name,
            } => format!("{}{name}", labels.prefix.as_str()),
        }
    }
}

impl Config {
    #[must_use]
    pub fn package_labels(&self, language: PackageLanguage) -> PackageLabels<'_> {
        match language {
            PackageLanguage::Rust => {
                let WorkspaceConfig {
                    auto_discover_cargo,
                    crate_label_prefix,
                    crate_label_color,
                    groups: _,
                } = &self.workspace;
                PackageLabels {
                    enabled: *auto_discover_cargo,
                    prefix: crate_label_prefix,
                    color: crate_label_color.as_ref(),
                }
            }
            PackageLanguage::Python => {
                let PythonConfig {
                    detect_tests: _,
                    discover_packages,
                    package_label_prefix,
                    package_label_color,
                    groups: _,
                } = &self.python;
                PackageLabels {
                    enabled: *discover_packages,
                    prefix: package_label_prefix,
                    color: package_label_color.as_ref(),
                }
            }
            PackageLanguage::TypeScript => {
                let TypeScriptConfig {
                    detect_tests: _,
                    discover_packages,
                    package_label_prefix,
                    package_label_color,
                    groups: _,
                } = &self.typescript;
                PackageLabels {
                    enabled: *discover_packages,
                    prefix: package_label_prefix,
                    color: package_label_color.as_ref(),
                }
            }
            PackageLanguage::C => {
                let CConfig {
                    discover_packages,
                    package_label_prefix,
                    package_label_color,
                    groups: _,
                } = &self.c;
                PackageLabels {
                    enabled: *discover_packages,
                    prefix: package_label_prefix,
                    color: package_label_color.as_ref(),
                }
            }
            PackageLanguage::Cpp => {
                let CppConfig {
                    discover_packages,
                    package_label_prefix,
                    package_label_color,
                    groups: _,
                } = &self.cpp;
                PackageLabels {
                    enabled: *discover_packages,
                    prefix: package_label_prefix,
                    color: package_label_color.as_ref(),
                }
            }
        }
    }

    /// The name of the package's own label, which reports show for an area that is in no group.
    #[must_use]
    pub fn area_name(&self, area: &Area) -> String {
        let Area::Package { language, name } = area;
        format!("{}{name}", self.package_labels(*language).prefix.as_str())
    }

    /// The groups that label the packages of one language.
    #[must_use]
    pub fn package_groups(&self, language: PackageLanguage) -> &[PackageGroup] {
        match language {
            PackageLanguage::Rust => &self.workspace.groups,
            PackageLanguage::Python => &self.python.groups,
            PackageLanguage::TypeScript => &self.typescript.groups,
            PackageLanguage::C => &self.c.groups,
            PackageLanguage::Cpp => &self.cpp.groups,
        }
    }

    /// What an area is labeled by: one entry per group that lists the package, in configuration
    /// order, or its own package label when no group does.
    #[must_use]
    pub fn area_labels<'area>(&'area self, area: &'area Area) -> Vec<AreaLabel<'area>> {
        let Area::Package { language, name } = area;
        let groups: Vec<AreaLabel<'area>> = self
            .package_groups(*language)
            .iter()
            .filter(|group| group.contains(name))
            .map(|group| AreaLabel::Group {
                language: *language,
                group,
            })
            .collect();
        if groups.is_empty() {
            vec![AreaLabel::Package {
                language: *language,
                labels: self.package_labels(*language),
                name,
            }]
        } else {
            groups
        }
    }
}
