use er::Er;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PathPatterns {
    pub ignore_for_size: Vec<GlobPattern>,
    pub tests: Vec<GlobPattern>,
    pub docs: Vec<GlobPattern>,
    pub ci: Vec<GlobPattern>,
    pub examples: Vec<GlobPattern>,
    pub benches: Vec<GlobPattern>,
    pub tooling: Vec<GlobPattern>,
}

impl Default for PathPatterns {
    fn default() -> Self {
        let globs = |patterns: &[&'static str]| -> Vec<GlobPattern> {
            patterns
                .iter()
                .copied()
                .map(GlobPattern::built_in)
                .collect()
        };
        Self {
            ignore_for_size: globs(&[
                "**/Cargo.lock",
                "**/uv.lock",
                "**/poetry.lock",
                "**/pylock.toml",
                "**/pylock.*.toml",
                "**/package-lock.json",
                "**/yarn.lock",
                "**/pnpm-lock.yaml",
                "**/bun.lock",
                "**/bun.lockb",
            ]),
            tests: globs(&[
                "**/tests/**",
                "**/tests.rs",
                "**/test/**",
                "**/__tests__/**",
                "**/__mocks__/**",
                "**/__snapshots__/**",
                "**/snapshots/*.snap",
                "**/integration-tests/**",
                "**/e2e/**",
            ]),
            docs: globs(&["docs/**", "**/*.md"]),
            ci: globs(&[".github/**", ".gitlab-ci.yml", ".forgejo/**"]),
            examples: globs(&["examples/**"]),
            benches: globs(&["benches/**"]),
            tooling: globs(&["scripts/**", "justfile", "**/justfile", "**/*.just"]),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct GlobPattern(String);

#[derive(Er)]
pub struct InvalidGlobPatternError {
    pub glob_pattern: String,
    pub msg: &'static str,
}

impl GlobPattern {
    fn built_in(glob_pattern: &'static str) -> Self {
        debug_assert!(
            Self::try_from(glob_pattern.to_owned()).is_ok(),
            "built-in glob pattern is valid"
        );
        Self(glob_pattern.to_owned())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for GlobPattern {
    type Error = InvalidGlobPatternError;

    fn try_from(glob_pattern: String) -> Result<Self, Self::Error> {
        if glob_pattern.trim().is_empty() {
            Err(InvalidGlobPatternError::new(
                glob_pattern,
                "must not be blank",
            ))
        } else {
            Ok(Self(glob_pattern))
        }
    }
}
