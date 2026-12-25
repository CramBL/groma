use camino::Utf8Path;
use er::ErResult;
use groma_model::RevisionId;
use groma_vcs::VcsProvider;

use super::source_classification::classify_cpp_source;
use crate::language::parser::ParseSourceError;
use crate::language::{Language, PackageFile, ResolvePackageError, ResolveTestOnlyError};
use crate::lines::ClassifiedSource;

#[derive(Debug, Default)]
pub(crate) struct CppLanguage;

impl Language for CppLanguage {
    fn analyzer_name(&self) -> &'static str {
        "cpp-tree-sitter"
    }

    fn is_source_file(&self, path: &Utf8Path) -> bool {
        matches!(
            path.extension(),
            Some("cc" | "cpp" | "cxx" | "hpp" | "hh" | "hxx" | "ipp" | "tpp")
        )
    }

    fn is_package_manifest(&self, _path: &Utf8Path) -> bool {
        false
    }

    fn classify_source(
        &self,
        _path: &Utf8Path,
        source: &[u8],
    ) -> ErResult<ClassifiedSource, ParseSourceError> {
        classify_cpp_source(source)
    }

    fn is_test_only(
        &mut self,
        _vcs: &dyn VcsProvider,
        _revision: &RevisionId,
        _path: &Utf8Path,
    ) -> ErResult<bool, ResolveTestOnlyError> {
        Ok(false)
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
