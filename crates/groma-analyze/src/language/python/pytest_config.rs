use camino::{Utf8Path, Utf8PathBuf};
use er::{Er, ErContextExt as _, ErResult};
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use serde::Deserialize;

/// The files pytest reads its configuration from, in its order of precedence. Its INI files are
/// left out.
pub(super) const PYTEST_CONFIG_FILES: [&str; 3] = ["pytest.toml", ".pytest.toml", PYPROJECT];

const PYPROJECT: &str = "pyproject.toml";

/// Where pytest looks for tests, as far as a project configures it.
#[derive(Debug)]
pub(super) struct PytestConfig {
    /// The directory of the configuration file, which the test paths are relative to.
    pub(super) directory: Utf8PathBuf,
    /// `None` when the project leaves the test paths open.
    pub(super) testpaths: Option<GlobSet>,
    python_files: GlobSet,
    /// The directory that holds the project's modules.
    pub(super) module_root: Utf8PathBuf,
}

#[derive(Er)]
pub(super) struct ReadPytestConfigError {
    path: Utf8PathBuf,
}

#[derive(Deserialize)]
struct PytestToml {
    #[serde(default)]
    pytest: PytestOptions,
}

#[derive(Deserialize)]
struct PyprojectToml {
    #[serde(default)]
    tool: Tools,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
struct Tools {
    pytest: Option<PytestTable>,
    #[serde(default)]
    uv: UvTable,
}

#[derive(Deserialize)]
struct PytestTable {
    ini_options: Option<PytestOptions>,
    #[serde(flatten)]
    options: PytestOptions,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
struct UvTable {
    #[serde(default)]
    build_backend: UvBuildBackend,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
struct UvBuildBackend {
    module_root: Option<Utf8PathBuf>,
}

#[derive(Default, Deserialize)]
struct PytestOptions {
    testpaths: Option<Patterns>,
    python_files: Option<Patterns>,
}

/// The INI-style tables also accept several patterns in one string.
#[derive(Deserialize)]
#[serde(untagged)]
enum Patterns {
    Separated(String),
    List(Vec<String>),
}

impl Patterns {
    fn into_vec(self) -> Vec<String> {
        match self {
            Self::Separated(patterns) => patterns.split_whitespace().map(str::to_owned).collect(),
            Self::List(patterns) => patterns,
        }
    }
}

impl PytestConfig {
    /// The pytest configuration in the file at `path`, or `None` when it holds none.
    pub(super) fn parse(
        path: &Utf8Path,
        content: &[u8],
    ) -> ErResult<Option<Self>, ReadPytestConfigError> {
        let (options, module_root) = if path.file_name() == Some(PYPROJECT) {
            let PyprojectToml {
                tool: Tools { pytest, uv },
            } = toml::from_slice(content).er(path)?;
            let Some(PytestTable {
                ini_options,
                options,
            }) = pytest
            else {
                return Ok(None);
            };
            (ini_options.unwrap_or(options), uv.build_backend.module_root)
        } else {
            let PytestToml { pytest } = toml::from_slice(content).er(path)?;
            (pytest, None)
        };
        let PytestOptions {
            testpaths,
            python_files,
        } = options;

        let testpaths = testpaths
            .map(Patterns::into_vec)
            .filter(|testpaths| !testpaths.is_empty())
            .map(|testpaths| {
                compile_glob_set(testpaths.iter().map(|testpath| {
                    let testpath = testpath.trim_end_matches('/');
                    testpath.strip_prefix("./").unwrap_or(testpath)
                }))
            })
            .transpose()
            .er(path)?;
        let python_files = python_files.map(Patterns::into_vec).unwrap_or_default();
        Ok(Some(Self {
            directory: path
                .parent()
                .unwrap_or_else(|| Utf8Path::new(""))
                .to_owned(),
            testpaths,
            python_files: compile_glob_set(python_files.iter().map(String::as_str)).er(path)?,
            module_root: module_root.unwrap_or_else(|| Utf8PathBuf::from("src")),
        }))
    }

    pub(super) fn is_testpath(&self, relative_directory: &Utf8Path) -> bool {
        let directory = if relative_directory == "" {
            Utf8Path::new(".")
        } else {
            relative_directory
        };
        self.testpaths
            .as_ref()
            .is_some_and(|testpaths| testpaths.is_match(directory))
    }

    /// Whether a custom pattern collects the file. Projects collect doctests with patterns such
    /// as `*.py`, which say nothing about tests and are ignored.
    pub(super) fn matches_custom_test_file_pattern(&self, file_name: &str) -> bool {
        self.python_files.is_match(file_name) && !self.python_files.is_match("__init__.py")
    }
}

fn compile_glob_set<'pattern>(
    patterns: impl Iterator<Item = &'pattern str>,
) -> Result<GlobSet, globset::Error> {
    let mut glob_set = GlobSetBuilder::new();
    for pattern in patterns {
        glob_set.add(GlobBuilder::new(pattern).literal_separator(true).build()?);
    }
    glob_set.build()
}
