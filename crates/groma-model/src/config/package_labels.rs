use super::{Config, PythonConfig, WorkspaceConfig};
use crate::{Area, HexColor, LabelPrefix, PackageLanguage};

/// How the packages of one language are labeled.
#[derive(Clone, Copy, Debug)]
pub struct PackageLabels<'config> {
    /// Whether packages of this language are discovered and get labels.
    pub enabled: bool,
    pub prefix: &'config LabelPrefix,
    pub color: Option<&'config HexColor>,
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
                } = &self.python;
                PackageLabels {
                    enabled: *discover_packages,
                    prefix: package_label_prefix,
                    color: package_label_color.as_ref(),
                }
            }
        }
    }

    /// The name reports show for an area, which is also the name of its label.
    #[must_use]
    pub fn area_name(&self, area: &Area) -> String {
        let Area::Package { language, name } = area;
        format!("{}{name}", self.package_labels(*language).prefix.as_str())
    }
}
