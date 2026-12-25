use camino::Utf8Path;
use er::ErResult;
use groma_model::{Config, PackageLanguage, RevisionId};
use groma_vcs::VcsProvider;

use super::source_classification::classify_cpp_source;
use crate::language::cmake::CMakeManifestFormat;
use crate::language::manifest_packages::ManifestPackages;
use crate::language::parser::ParseSourceError;
use crate::language::{Language, PackageFile, ResolvePackageError, ResolveTestOnlyError};
use crate::lines::ClassifiedSource;
use crate::path_classification::PathClassifier;

#[derive(Debug)]
pub(crate) struct CppLanguage {
    packages: Option<ManifestPackages<CMakeManifestFormat>>,
}

impl CppLanguage {
    pub(crate) fn new(config: &Config, path_classifier: &PathClassifier) -> Self {
        Self {
            packages: config.cpp.discover_packages.then(|| {
                ManifestPackages::new(
                    CMakeManifestFormat::new(PackageLanguage::Cpp),
                    path_classifier.clone(),
                )
            }),
        }
    }
}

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

    fn is_package_manifest(&self, path: &Utf8Path) -> bool {
        path.file_name() == Some("CMakeLists.txt")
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
        vcs: &dyn VcsProvider,
        revision: &RevisionId,
        path: &Utf8Path,
    ) -> ErResult<Option<PackageFile>, ResolvePackageError> {
        self.packages.as_mut().map_or(Ok(None), |packages| {
            packages.resolve_owning_package(vcs, revision, path)
        })
    }
}
