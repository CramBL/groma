use camino::Utf8Path;
use er::ErResult;
use groma_model::RevisionId;
use groma_vcs::VcsProvider;

use super::source_classification::classify_just_source;
use crate::language::parser::ParseSourceError;
use crate::language::{Language, PackageFile, ResolvePackageError, ResolveTestOnlyError};
use crate::lines::ClassifiedSource;

#[derive(Debug, Default)]
pub(crate) struct JustLanguage;

impl Language for JustLanguage {
    fn analyzer_name(&self) -> &'static str {
        "just-lexer"
    }

    fn is_source_file(&self, path: &Utf8Path) -> bool {
        path.file_name().is_some_and(|name| {
            name.eq_ignore_ascii_case("justfile") || name.eq_ignore_ascii_case(".justfile")
        }) || matches!(path.extension(), Some("just"))
    }

    fn is_package_manifest(&self, _path: &Utf8Path) -> bool {
        false
    }

    fn classify_source(
        &self,
        _path: &Utf8Path,
        source: &[u8],
    ) -> ErResult<ClassifiedSource, ParseSourceError> {
        Ok(classify_just_source(source))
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
