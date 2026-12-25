use std::fmt::Debug;

use camino::{Utf8Path, Utf8PathBuf};
use er::{Er, ErResult};
use groma_model::{Area, RevisionId};
use groma_vcs::VcsProvider;

use super::parser::ParseSourceError;
use crate::lines::ClassifiedSource;

/// Everything groma knows about one programming language.
///
/// An implementation lives for one analysis, so it can cache what it reads from the repository.
pub(crate) trait Language: Debug {
    /// Names the analyzer in reports.
    fn analyzer_name(&self) -> &'static str;

    fn is_source_file(&self, path: &Utf8Path) -> bool;

    /// Whether `path` is the file that declares a package in this language.
    fn is_package_manifest(&self, path: &Utf8Path) -> bool;

    fn classify_source(
        &self,
        path: &Utf8Path,
        source: &[u8],
    ) -> ErResult<ClassifiedSource, ParseSourceError>;

    /// Whether a source file only holds test code, judged by the repository around it rather than
    /// by the configured paths.
    fn is_test_only(
        &mut self,
        vcs: &dyn VcsProvider,
        revision: &RevisionId,
        path: &Utf8Path,
    ) -> ErResult<bool, ResolveTestOnlyError>;

    /// The package of this language that owns `path`, which need not be a source file.
    fn resolve_owning_package(
        &mut self,
        vcs: &dyn VcsProvider,
        revision: &RevisionId,
        path: &Utf8Path,
    ) -> ErResult<Option<PackageFile>, ResolvePackageError>;
}

/// What a file is to the package that owns it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PackageTarget {
    Example,
    Bench,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PackageFile {
    pub(crate) area: Area,
    pub(crate) target: PackageTarget,
}

#[derive(Er)]
pub(crate) struct ResolveTestOnlyError {
    path: Utf8PathBuf,
}

#[derive(Er)]
pub(crate) struct ResolvePackageError {
    revision: RevisionId,
    path: Utf8PathBuf,
}
