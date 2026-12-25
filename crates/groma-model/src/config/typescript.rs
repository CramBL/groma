use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TypeScriptConfig {
    /// Whether test files, test directories and test runner configs are recognized by TypeScript
    /// and JavaScript conventions, on top of `paths.tests`.
    pub detect_tests: bool,
}

impl Default for TypeScriptConfig {
    fn default() -> Self {
        Self { detect_tests: true }
    }
}
