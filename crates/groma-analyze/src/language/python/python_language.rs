use camino::Utf8Path;
use er::ErResult;
use groma_model::{Config, RevisionId};
use groma_vcs::VcsProvider;

use super::source_classification::classify_python_source;
use super::test_files::TestFiles;
use crate::language::parser::ParseSourceError;
use crate::language::{Language, PackageFile, ResolvePackageError, ResolveTestOnlyError};
use crate::lines::ClassifiedSource;

#[derive(Debug)]
pub(crate) struct PythonLanguage {
    test_files: Option<TestFiles>,
}

impl PythonLanguage {
    pub(crate) fn new(config: &Config) -> Self {
        Self {
            test_files: config.python.detect_tests.then(TestFiles::default),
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

    fn classify_source(&self, source: &[u8]) -> ErResult<ClassifiedSource, ParseSourceError> {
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
        _vcs: &dyn VcsProvider,
        _revision: &RevisionId,
        _path: &Utf8Path,
    ) -> ErResult<Option<PackageFile>, ResolvePackageError> {
        Ok(None)
    }
}
