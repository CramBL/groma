use camino::Utf8Path;
use er::ErResult;
use groma_model::{Config, RevisionId};
use groma_vcs::VcsProvider;

use super::source_classification::classify_typescript_source;
use super::test_files::is_test_file;
use crate::language::parser::ParseSourceError;
use crate::language::{Language, PackageFile, ResolvePackageError, ResolveTestOnlyError};
use crate::lines::ClassifiedSource;

#[derive(Debug)]
pub(crate) struct TypeScriptLanguage {
    detect_tests: bool,
}

impl TypeScriptLanguage {
    pub(crate) fn new(config: &Config) -> Self {
        Self {
            detect_tests: config.typescript.detect_tests,
        }
    }
}

impl Language for TypeScriptLanguage {
    fn analyzer_name(&self) -> &'static str {
        "typescript-tree-sitter"
    }

    fn is_source_file(&self, path: &Utf8Path) -> bool {
        is_typescript_or_javascript_path(path)
    }

    fn is_package_manifest(&self, _path: &Utf8Path) -> bool {
        false
    }

    fn classify_source(
        &self,
        path: &Utf8Path,
        source: &[u8],
    ) -> ErResult<ClassifiedSource, ParseSourceError> {
        classify_typescript_source(path, source)
    }

    fn is_test_only(
        &mut self,
        _vcs: &dyn VcsProvider,
        _revision: &RevisionId,
        path: &Utf8Path,
    ) -> ErResult<bool, ResolveTestOnlyError> {
        Ok(self.detect_tests && is_test_file(path))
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

pub(super) fn is_typescript_or_javascript_path(path: &Utf8Path) -> bool {
    matches!(
        path.extension(),
        Some("ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs")
    )
}
