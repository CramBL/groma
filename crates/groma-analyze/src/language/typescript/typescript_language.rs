use camino::Utf8Path;
use er::ErResult;
use groma_model::{Config, RevisionId};
use groma_vcs::VcsProvider;

use super::package_manifest::{PACKAGE_JSON, TypeScriptManifestFormat};
use super::source_classification::classify_typescript_source;
use super::test_files::is_test_file;
use crate::language::manifest_packages::ManifestPackages;
use crate::language::parser::ParseSourceError;
use crate::language::{Language, PackageFile, ResolvePackageError, ResolveTestOnlyError};
use crate::lines::ClassifiedSource;
use crate::path_classification::PathClassifier;

#[derive(Debug)]
pub(crate) struct TypeScriptLanguage {
    detect_tests: bool,
    packages: Option<ManifestPackages<TypeScriptManifestFormat>>,
}

impl TypeScriptLanguage {
    pub(crate) fn new(config: &Config, path_classifier: &PathClassifier) -> Self {
        Self {
            detect_tests: config.typescript.detect_tests,
            packages: config
                .typescript
                .discover_packages
                .then(|| ManifestPackages::new(TypeScriptManifestFormat, path_classifier.clone())),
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

    fn is_package_manifest(&self, path: &Utf8Path) -> bool {
        path.file_name() == Some(PACKAGE_JSON)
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
        vcs: &dyn VcsProvider,
        revision: &RevisionId,
        path: &Utf8Path,
    ) -> ErResult<Option<PackageFile>, ResolvePackageError> {
        if !self.is_source_file(path)
            && !self.is_package_manifest(path)
            && !is_tsconfig_file(path)
            && !is_web_asset_or_snapshot(path)
        {
            return Ok(None);
        }
        self.packages.as_mut().map_or(Ok(None), |packages| {
            packages.resolve_owning_package(vcs, revision, path)
        })
    }
}

pub(super) fn is_typescript_or_javascript_path(path: &Utf8Path) -> bool {
    matches!(
        path.extension(),
        Some("ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs")
    )
}

fn is_web_asset_or_snapshot(path: &Utf8Path) -> bool {
    matches!(
        path.extension(),
        Some("css" | "scss" | "sass" | "less" | "html" | "htm" | "snap")
    )
}

fn is_tsconfig_file(path: &Utf8Path) -> bool {
    let Some(file_name) = path.file_name() else {
        return false;
    };
    if path.extension() != Some("json") {
        return false;
    }
    matches!(file_name, "tsconfig.json" | "jsconfig.json")
        || file_name.starts_with("tsconfig.")
        || file_name.starts_with("jsconfig.")
}
