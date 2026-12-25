use camino::Utf8Path;
use er::ErResult;
use groma_model::{Config, PackageLanguage, RevisionId};
use groma_vcs::VcsProvider;

use super::source_classification::classify_c_source;
use crate::language::cmake::CMakeManifestFormat;
use crate::language::manifest_packages::ManifestPackages;
use crate::language::parser::ParseSourceError;
use crate::language::{Language, PackageFile, ResolvePackageError, ResolveTestOnlyError};
use crate::lines::ClassifiedSource;
use crate::path_classification::PathClassifier;

#[derive(Debug)]
pub(crate) struct CLanguage {
    packages: Option<ManifestPackages<CMakeManifestFormat>>,
}

impl CLanguage {
    pub(crate) fn new(config: &Config, path_classifier: &PathClassifier) -> Self {
        Self {
            packages: config.c.discover_packages.then(|| {
                ManifestPackages::new(
                    CMakeManifestFormat::new(PackageLanguage::C),
                    path_classifier.clone(),
                )
            }),
        }
    }
}

impl Language for CLanguage {
    fn analyzer_name(&self) -> &'static str {
        "c-tree-sitter"
    }

    fn is_source_file(&self, path: &Utf8Path) -> bool {
        matches!(path.extension(), Some("c" | "h"))
    }

    fn is_package_manifest(&self, path: &Utf8Path) -> bool {
        path.file_name() == Some("CMakeLists.txt")
    }

    fn classify_source(
        &self,
        _path: &Utf8Path,
        source: &[u8],
    ) -> ErResult<ClassifiedSource, ParseSourceError> {
        classify_c_source(source)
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
        vcs: &dyn VcsProvider,
        revision: &RevisionId,
        path: &Utf8Path,
    ) -> ErResult<Option<PackageFile>, ResolvePackageError> {
        self.packages.as_mut().map_or(Ok(None), |packages| {
            packages.resolve_owning_package(vcs, revision, path)
        })
    }
}
