use std::collections::HashMap;
use std::fmt::Debug;
use std::rc::Rc;

use camino::{Utf8Path, Utf8PathBuf};
use er::{Er, ErContextExt as _, ErResult};
use globset::{GlobBuilder, GlobMatcher};
use groma_model::{Area, PackageLanguage, PathCategory, RevisionId};
use groma_vcs::VcsProvider;

use crate::language::{PackageFile, PackageTarget, ResolvePackageError};
use crate::path_classification::PathClassifier;

/// What a directory's manifest files say about its package name and workspace membership.
#[derive(Debug)]
pub(super) struct DirectoryPackage {
    /// The package name declared in this directory, if any.
    pub(super) name: Option<String>,
    /// The workspace members declared in this directory, if it is a workspace root.
    pub(super) workspace: Option<WorkspaceMembers>,
}

/// Ordered workspace member patterns. A `!`-prefixed pattern excludes directories matched by
/// earlier patterns when negation is enabled.
#[derive(Debug)]
pub(super) struct WorkspaceMembers {
    rules: Vec<WorkspaceRule>,
}

#[derive(Debug)]
struct WorkspaceRule {
    excluded: bool,
    matcher: GlobMatcher,
}

impl WorkspaceMembers {
    /// Compiles inclusion-only workspace member patterns.
    pub(super) fn from_inclusions(patterns: &[String]) -> Result<Self, globset::Error> {
        Self::compile(patterns, false)
    }

    /// Compiles workspace member patterns where a leading `!` excludes matching directories.
    pub(super) fn from_patterns(patterns: &[String]) -> Result<Self, globset::Error> {
        Self::compile(patterns, true)
    }

    fn compile(patterns: &[String], allow_negation: bool) -> Result<Self, globset::Error> {
        let mut rules = Vec::with_capacity(patterns.len());
        for raw_pattern in patterns {
            let (excluded, pattern) = if allow_negation {
                raw_pattern
                    .strip_prefix('!')
                    .map_or((false, raw_pattern.as_str()), |pattern| (true, pattern))
            } else {
                (false, raw_pattern.as_str())
            };
            let pattern = pattern.trim_end_matches('/');
            let pattern = pattern.strip_prefix("./").unwrap_or(pattern);
            let matcher = GlobBuilder::new(pattern)
                .literal_separator(true)
                .build()?
                .compile_matcher();
            rules.push(WorkspaceRule { excluded, matcher });
        }
        Ok(Self { rules })
    }

    pub(super) fn matches_member_pattern(&self, relative_directory: &Utf8Path) -> bool {
        let mut matched = false;
        for rule in &self.rules {
            if rule.matcher.is_match(relative_directory) {
                matched = !rule.excluded;
            }
        }
        matched
    }
}

#[derive(Er)]
pub(super) struct ReadManifestError;

/// Language-specific manifest reading for [`ManifestPackages`].
pub(super) trait ManifestFormat: Debug {
    fn language(&self) -> PackageLanguage;

    /// The primary manifest file name used to check whether a package itself lives under
    /// repository tooling.
    fn manifest_file_name(&self) -> &'static str;

    /// Directory names that mark nested projects as test suites or test data.
    fn test_directory_names(&self) -> &'static [&'static str];

    fn read_directory(
        &self,
        vcs: &dyn VcsProvider,
        revision: &RevisionId,
        directory: &Utf8Path,
    ) -> ErResult<Option<DirectoryPackage>, ReadManifestError>;
}

/// Finds packages described by per-directory manifests, respecting workspaces, test fixtures and
/// repository tooling.
#[derive(Debug)]
pub(super) struct ManifestPackages<F: ManifestFormat> {
    format: F,
    path_classifier: PathClassifier,
    package_by_directory: HashMap<(RevisionId, Utf8PathBuf), Option<Rc<DirectoryPackage>>>,
}

struct Project<'path> {
    name: String,
    directory: &'path Utf8Path,
}

impl<F: ManifestFormat> ManifestPackages<F> {
    pub(super) fn new(format: F, path_classifier: PathClassifier) -> Self {
        Self {
            format,
            path_classifier,
            package_by_directory: HashMap::new(),
        }
    }

    /// The package that owns `path`: the nearest qualifying manifest above it.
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
                language: self.format.language(),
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
    ) -> ErResult<Option<Project<'path>>, ReadManifestError> {
        for directory in path.ancestors().skip(1) {
            let Some(manifest) = self.read_directory_package(vcs, revision, directory)? else {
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

    /// Whether a named project is a package of the repository, and not one that tests run on. An
    /// enclosing workspace decides when there is one.
    fn is_package(
        &mut self,
        vcs: &dyn VcsProvider,
        revision: &RevisionId,
        directory: &Utf8Path,
        manifest: &DirectoryPackage,
    ) -> ErResult<bool, ReadManifestError> {
        if manifest.workspace.is_none() {
            for root in directory.ancestors().skip(1) {
                if let Some(enclosing) = self.read_directory_package(vcs, revision, root)?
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

    /// Whether a project or workspace among the tests is data for them. Without a package of the
    /// same language around it, it is a standalone test suite, such as one that checks a Rust
    /// program.
    fn is_test_data(
        &mut self,
        vcs: &dyn VcsProvider,
        revision: &RevisionId,
        directory: &Utf8Path,
    ) -> ErResult<bool, ReadManifestError> {
        if !has_component(directory, self.format.test_directory_names()) {
            return Ok(false);
        }
        if is_among_fixtures(directory) {
            return Ok(true);
        }
        for enclosing in directory.ancestors().skip(1) {
            let manifest = self.read_directory_package(vcs, revision, enclosing)?;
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
        is_tooling(path) && !is_tooling(&project_directory.join(self.format.manifest_file_name()))
    }

    fn read_directory_package(
        &mut self,
        vcs: &dyn VcsProvider,
        revision: &RevisionId,
        directory: &Utf8Path,
    ) -> ErResult<Option<Rc<DirectoryPackage>>, ReadManifestError> {
        let cache_key = (revision.clone(), directory.to_owned());
        if let Some(package) = self.package_by_directory.get(&cache_key) {
            return Ok(package.clone());
        }
        let package = self
            .format
            .read_directory(vcs, revision, directory)?
            .map(Rc::new);
        self.package_by_directory.insert(cache_key, package.clone());
        Ok(package)
    }
}

fn is_among_fixtures(directory: &Utf8Path) -> bool {
    has_component(
        directory,
        &[
            "__fixtures__",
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
