use std::collections::HashMap;
use std::rc::Rc;

use camino::{Utf8Path, Utf8PathBuf};
use er::{Er, ErContextExt as _, ErResult};
use groma_model::{Area, PackageLanguage, PathCategory, RevisionId};
use groma_vcs::VcsProvider;

use super::project_manifest::{PYPROJECT, ProjectManifest};
use crate::language::{PackageFile, PackageTarget, ResolvePackageError};
use crate::path_classification::PathClassifier;

/// Finds the Python projects of a repository, each described by a `pyproject.toml` with a name.
#[derive(Debug)]
pub(super) struct PythonPackages {
    path_classifier: PathClassifier,
    manifest_by_directory: HashMap<(RevisionId, Utf8PathBuf), Option<Rc<ProjectManifest>>>,
}

#[derive(Er)]
struct ReadProjectManifestError;

struct Project<'path> {
    name: String,
    directory: &'path Utf8Path,
}

impl PythonPackages {
    pub(super) fn new(path_classifier: PathClassifier) -> Self {
        Self {
            path_classifier,
            manifest_by_directory: HashMap::new(),
        }
    }

    /// The project that owns a Python file or a `pyproject.toml`: the nearest one above it.
    pub(super) fn resolve_owning_package(
        &mut self,
        vcs: &dyn VcsProvider,
        revision: &RevisionId,
        path: &Utf8Path,
    ) -> ErResult<Option<PackageFile>, ResolvePackageError> {
        let Some(Project { name, directory }) = self
            .find_owning_project(vcs, revision, path)
            .er(|()| (revision.clone(), path))?
        else {
            return Ok(None);
        };
        if self.is_repository_tooling(path, directory) {
            return Ok(None);
        }
        Ok(Some(PackageFile {
            area: Area::Package {
                language: PackageLanguage::Python,
                name,
            },
            target: classify_package_target(directory, path),
        }))
    }

    fn find_owning_project<'path>(
        &mut self,
        vcs: &dyn VcsProvider,
        revision: &RevisionId,
        path: &'path Utf8Path,
    ) -> ErResult<Option<Project<'path>>, ReadProjectManifestError> {
        for directory in path.ancestors().skip(1) {
            let Some(manifest) = self.read_project_manifest(vcs, revision, directory)? else {
                continue;
            };
            if let Some(name) = &manifest.name
                && self.is_package(vcs, revision, directory, &manifest)?
            {
                return Ok(Some(Project {
                    name: name.clone(),
                    directory,
                }));
            }
        }
        Ok(None)
    }

    /// Whether a named project is a package of the repository, and not one that tests run on. The
    /// uv workspace around it decides when there is one.
    fn is_package(
        &mut self,
        vcs: &dyn VcsProvider,
        revision: &RevisionId,
        directory: &Utf8Path,
        manifest: &ProjectManifest,
    ) -> ErResult<bool, ReadProjectManifestError> {
        if manifest.workspace.is_none() {
            for root in directory.ancestors().skip(1) {
                if let Some(enclosing) = self.read_project_manifest(vcs, revision, root)?
                    && let Some(workspace) = &enclosing.workspace
                {
                    let is_member = directory
                        .strip_prefix(root)
                        .is_ok_and(|member| workspace.matches_member_pattern(member));
                    return Ok(is_member && !self.is_test_data(vcs, revision, root)?);
                }
            }
        }
        Ok(!self.is_test_data(vcs, revision, directory)?)
    }

    /// Whether a project or workspace among the tests is data for them. Without a Python project
    /// around it, it is a test suite, such as one that checks a Rust program.
    fn is_test_data(
        &mut self,
        vcs: &dyn VcsProvider,
        revision: &RevisionId,
        directory: &Utf8Path,
    ) -> ErResult<bool, ReadProjectManifestError> {
        if !is_among_tests(directory) {
            return Ok(false);
        }
        if is_among_fixtures(directory) {
            return Ok(true);
        }
        for enclosing in directory.ancestors().skip(1) {
            let manifest = self.read_project_manifest(vcs, revision, enclosing)?;
            if manifest.is_some_and(|manifest| manifest.name.is_some()) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Repository tooling is no part of the project at the root, but a project can itself be
    /// tooling.
    fn is_repository_tooling(&self, path: &Utf8Path, project_directory: &Utf8Path) -> bool {
        let is_tooling =
            |path: &Utf8Path| self.path_classifier.category(path) == PathCategory::Tooling;
        is_tooling(path) && !is_tooling(&project_directory.join(PYPROJECT))
    }

    fn read_project_manifest(
        &mut self,
        vcs: &dyn VcsProvider,
        revision: &RevisionId,
        directory: &Utf8Path,
    ) -> ErResult<Option<Rc<ProjectManifest>>, ReadProjectManifestError> {
        let cache_key = (revision.clone(), directory.to_owned());
        if let Some(manifest) = self.manifest_by_directory.get(&cache_key) {
            return Ok(manifest.clone());
        }
        let manifest_path = directory.join(PYPROJECT);
        let manifest = vcs
            .read_file_at(revision, &manifest_path)
            .er(())?
            .and_then(|content| {
                ProjectManifest::parse(&manifest_path, &content)
                    .inspect_err(|error| {
                        tracing::warn!(
                            revision = revision.as_str(),
                            report = %error.er_report(),
                            "ignoring unreadable Python project"
                        );
                    })
                    .ok()
            })
            .map(Rc::new);
        self.manifest_by_directory
            .insert(cache_key, manifest.clone());
        Ok(manifest)
    }
}

fn is_among_tests(directory: &Utf8Path) -> bool {
    has_component(directory, &["test", "tests"])
}

fn is_among_fixtures(directory: &Utf8Path) -> bool {
    has_component(
        directory,
        &[
            "data",
            "fixtures",
            "resources",
            "test-data",
            "test_data",
            "testdata",
        ],
    )
}

fn has_component(directory: &Utf8Path, names: &[&str]) -> bool {
    directory
        .components()
        .any(|component| names.contains(&component.as_str()))
}

fn classify_package_target(project_directory: &Utf8Path, path: &Utf8Path) -> PackageTarget {
    let directory = path
        .strip_prefix(project_directory)
        .ok()
        .filter(|relative_path| relative_path.components().count() > 1)
        .and_then(|relative_path| relative_path.components().next());
    match directory.map(|directory| directory.as_str()) {
        Some("examples") => PackageTarget::Example,
        Some("benches" | "benchmarks") => PackageTarget::Bench,
        _ => PackageTarget::Other,
    }
}
