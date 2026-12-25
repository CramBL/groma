use camino::Utf8Path;
use er::ErResult;
use groma_model::{Config, RevisionId};
use groma_vcs::VcsProvider;

use super::project_manifest::{PYPROJECT, PythonManifestFormat};
use super::source_classification::classify_python_source;
use super::test_files::TestFiles;
use crate::language::manifest_packages::ManifestPackages;
use crate::language::parser::ParseSourceError;
use crate::language::{Language, PackageFile, ResolvePackageError, ResolveTestOnlyError};
use crate::lines::ClassifiedSource;
use crate::path_classification::PathClassifier;

#[derive(Debug)]
pub(crate) struct PythonLanguage {
    test_files: Option<TestFiles>,
    packages: Option<ManifestPackages<PythonManifestFormat>>,
}

impl PythonLanguage {
    pub(crate) fn new(config: &Config, path_classifier: &PathClassifier) -> Self {
        Self {
            test_files: config.python.detect_tests.then(TestFiles::default),
            packages: config
                .python
                .discover_packages
                .then(|| ManifestPackages::new(PythonManifestFormat, path_classifier.clone())),
        }
    }
}

impl Language for PythonLanguage {
    fn analyzer_name(&self) -> &'static str {
        "python-tree-sitter"
    }

    fn is_source_file(&self, path: &Utf8Path) -> bool {
        matches!(path.extension(), Some("py" | "pyi"))
    }

    fn is_package_manifest(&self, path: &Utf8Path) -> bool {
        path.file_name() == Some(PYPROJECT)
    }

    fn classify_source(
        &self,
        _path: &Utf8Path,
        source: &[u8],
    ) -> ErResult<ClassifiedSource, ParseSourceError> {
        classify_python_source(source)
    }

    fn is_test_only(
        &mut self,
        vcs: &dyn VcsProvider,
        revision: &RevisionId,
        path: &Utf8Path,
    ) -> ErResult<bool, ResolveTestOnlyError> {
        self.test_files.as_mut().map_or(Ok(false), |test_files| {
            test_files.is_test_file(vcs, revision, path)
        })
    }

    fn resolve_owning_package(
        &mut self,
        vcs: &dyn VcsProvider,
        revision: &RevisionId,
        path: &Utf8Path,
    ) -> ErResult<Option<PackageFile>, ResolvePackageError> {
        if !self.is_source_file(path) && !self.is_package_manifest(path) {
            return Ok(None);
        }
        self.packages.as_mut().map_or(Ok(None), |packages| {
            packages.resolve_owning_package(vcs, revision, path)
        })
    }
}
