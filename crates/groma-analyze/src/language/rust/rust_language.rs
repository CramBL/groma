use camino::Utf8Path;
use er::ErResult;
use groma_model::{AttributePath, Config, RevisionId};
use groma_vcs::VcsProvider;
use tree_sitter::Tree;

use super::cargo_packages::CargoPackages;
use super::module_gate_resolver::ModuleGateResolver;
use super::source_classification::classify_rust_source;
use crate::language::parser::{ParseSourceError, parse_source};
use crate::language::{Language, PackageFile, ResolvePackageError, ResolveTestOnlyError};
use crate::lines::ClassifiedSource;

#[derive(Debug)]
pub(crate) struct RustLanguage {
    test_attributes: Vec<AttributePath>,
    module_gates: ModuleGateResolver,
    cargo_packages: Option<CargoPackages>,
}

impl RustLanguage {
    pub(crate) fn new(config: &Config) -> Self {
        let test_attributes = config.rust.test_attributes.clone();
        Self {
            module_gates: ModuleGateResolver::new(test_attributes.clone()),
            test_attributes,
            cargo_packages: config
                .workspace
                .auto_discover_cargo
                .then(CargoPackages::default),
        }
    }
}

impl Language for RustLanguage {
    fn analyzer_name(&self) -> &'static str {
        "rust-tree-sitter"
    }

    fn is_source_file(&self, path: &Utf8Path) -> bool {
        path.extension() == Some("rs")
    }

    fn is_package_manifest(&self, path: &Utf8Path) -> bool {
        path.file_name() == Some("Cargo.toml")
    }

    fn classify_source(
        &self,
        _path: &Utf8Path,
        source: &[u8],
    ) -> ErResult<ClassifiedSource, ParseSourceError> {
        classify_rust_source(source, &self.test_attributes)
    }

    fn is_test_only(
        &mut self,
        vcs: &dyn VcsProvider,
        revision: &RevisionId,
        path: &Utf8Path,
    ) -> ErResult<bool, ResolveTestOnlyError> {
        self.module_gates.test_only(vcs, revision, path)
    }

    fn resolve_owning_package(
        &mut self,
        vcs: &dyn VcsProvider,
        revision: &RevisionId,
        path: &Utf8Path,
    ) -> ErResult<Option<PackageFile>, ResolvePackageError> {
        self.cargo_packages
            .as_mut()
            .map_or(Ok(None), |cargo_packages| {
                cargo_packages.resolve_owning_package(vcs, revision, path)
            })
    }
}

pub(super) fn parse_rust(source: &[u8]) -> ErResult<Tree, ParseSourceError> {
    parse_source(&tree_sitter_rust_orchard::LANGUAGE.into(), source)
}
