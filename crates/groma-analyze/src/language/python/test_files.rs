use std::collections::HashMap;
use std::rc::Rc;

use camino::{Utf8Path, Utf8PathBuf};
use er::{Er, ErContextExt as _, ErResult};
use groma_model::RevisionId;
use groma_vcs::{ReadFileAtError, VcsProvider};

use super::project_manifest::PYPROJECT;
use super::pytest_config::{PYTEST_CONFIG_FILES, PytestConfig};
use crate::language::ResolveTestOnlyError;

/// Recognizes test files the way pytest finds them.
#[derive(Debug, Default)]
pub(super) struct TestFiles {
    config_by_directory: HashMap<(RevisionId, Utf8PathBuf), Option<Rc<PytestConfig>>>,
}

#[derive(Er)]
struct ReadDirectoryConfigError;

impl TestFiles {
    pub(super) fn is_test_file(
        &mut self,
        vcs: &dyn VcsProvider,
        revision: &RevisionId,
        path: &Utf8Path,
    ) -> ErResult<bool, ResolveTestOnlyError> {
        let Some(file_name) = path.file_name() else {
            return Ok(false);
        };
        if has_conventional_test_name(file_name) {
            return Ok(true);
        }
        let Some(config) = self
            .find_nearest_pytest_config(vcs, revision, path)
            .er(path)?
        else {
            return Ok(false);
        };
        let Ok(relative_path) = path.strip_prefix(&config.directory) else {
            return Ok(false);
        };

        let testpaths: Vec<&Utf8Path> = relative_path
            .ancestors()
            .filter(|ancestor| config.is_testpath(ancestor))
            .collect();
        for testpath in &testpaths {
            if *testpath == relative_path || has_test_directory_name(testpath) {
                return Ok(true);
            }
            let is_project_code = *testpath == "" || *testpath == config.module_root;
            if !is_project_code
                && !is_in_package_or_nested_project(vcs, revision, &config, testpath, relative_path)
                    .er(path)?
            {
                return Ok(true);
            }
        }

        let in_testpaths = config.testpaths.is_none() || !testpaths.is_empty();
        Ok(in_testpaths && config.matches_custom_test_file_pattern(file_name))
    }

    /// The configuration pytest would use for a file: the nearest one above it.
    fn find_nearest_pytest_config(
        &mut self,
        vcs: &dyn VcsProvider,
        revision: &RevisionId,
        path: &Utf8Path,
    ) -> ErResult<Option<Rc<PytestConfig>>, ReadDirectoryConfigError> {
        for directory in path.ancestors().skip(1) {
            let config = self.read_pytest_config_in_directory(vcs, revision, directory)?;
            if config.is_some() {
                return Ok(config);
            }
        }
        Ok(None)
    }

    fn read_pytest_config_in_directory(
        &mut self,
        vcs: &dyn VcsProvider,
        revision: &RevisionId,
        directory: &Utf8Path,
    ) -> ErResult<Option<Rc<PytestConfig>>, ReadDirectoryConfigError> {
        let cache_key = (revision.clone(), directory.to_owned());
        if let Some(config) = self.config_by_directory.get(&cache_key) {
            return Ok(config.clone());
        }
        let mut directory_config = None;
        for file_name in PYTEST_CONFIG_FILES {
            let config_path = directory.join(file_name);
            let Some(content) = vcs.read_file_at(revision, &config_path).er(())? else {
                continue;
            };
            match PytestConfig::parse(&config_path, &content) {
                Ok(None) => {}
                Ok(Some(config)) => {
                    directory_config = Some(Rc::new(config));
                    break;
                }
                Err(error) => tracing::warn!(
                    revision = revision.as_str(),
                    report = %error.er_report(),
                    "ignoring unreadable pytest configuration"
                ),
            }
        }
        self.config_by_directory
            .insert(cache_key, directory_config.clone());
        Ok(directory_config)
    }
}

/// Whether a file in a test path belongs to a package or project there, as opposed to being a
/// loose test helper. Projects also point `testpaths` at the code that has the tests next to it.
fn is_in_package_or_nested_project(
    vcs: &dyn VcsProvider,
    revision: &RevisionId,
    config: &PytestConfig,
    testpath: &Utf8Path,
    relative_path: &Utf8Path,
) -> ErResult<bool, ReadFileAtError> {
    let directories = relative_path
        .ancestors()
        .skip(1)
        .take_while(|directory| directory.starts_with(testpath));
    for directory in directories {
        for marker in ["__init__.py", PYPROJECT] {
            let marker = config.directory.join(directory).join(marker);
            if vcs.read_file_at(revision, &marker)?.is_some() {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// The names pytest collects by default, its shared fixtures, and the module Django and unittest
/// projects keep tests in.
fn has_conventional_test_name(file_name: &str) -> bool {
    matches!(file_name, "conftest.py" | "tests.py")
        || file_name
            .strip_suffix(".py")
            .is_some_and(|stem| stem.starts_with("test_") || stem.ends_with("_test"))
}

fn has_test_directory_name(directory: &Utf8Path) -> bool {
    directory.file_name().is_some_and(|name| {
        name.split(|character: char| !character.is_alphanumeric())
            .any(|word| word == "test" || word == "testing" || word.ends_with("tests"))
    })
}
