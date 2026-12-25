use camino::Utf8Path;
use er::ErResult;
use groma_model::RevisionId;
use groma_vcs::VcsProvider;

use super::source_classification::classify_shell_source;
use crate::language::parser::ParseSourceError;
use crate::language::{Language, PackageFile, ResolvePackageError, ResolveTestOnlyError};
use crate::lines::ClassifiedSource;

#[derive(Debug, Default)]
pub(crate) struct ShellLanguage;

impl Language for ShellLanguage {
    fn analyzer_name(&self) -> &'static str {
        "bash-tree-sitter"
    }

    fn is_source_file(&self, path: &Utf8Path) -> bool {
        matches!(path.extension(), Some("sh" | "bash"))
    }

    fn is_package_manifest(&self, _path: &Utf8Path) -> bool {
        false
    }

    fn classify_source(
        &self,
        _path: &Utf8Path,
        source: &[u8],
    ) -> ErResult<ClassifiedSource, ParseSourceError> {
        classify_shell_source(source)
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
