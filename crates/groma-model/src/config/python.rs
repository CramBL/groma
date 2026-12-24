use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PythonConfig {
    /// Whether test files are recognized by pytest's conventions and configuration, on top of
    /// `paths.tests`.
    pub detect_tests: bool,
}

impl Default for PythonConfig {
    fn default() -> Self {
        Self { detect_tests: true }
    }
}
