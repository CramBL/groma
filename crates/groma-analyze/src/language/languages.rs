use camino::Utf8Path;
use er::ErResult;
use groma_model::{Config, RevisionId};
use groma_vcs::VcsProvider;

use super::c::CLanguage;
use super::cmake::CMakeLanguage;
use super::cpp::CppLanguage;
use super::css::CssLanguage;
use super::html::HtmlLanguage;
use super::just::JustLanguage;
use super::python::PythonLanguage;
use super::rust::RustLanguage;
use super::shell::ShellLanguage;
use super::toml::TomlLanguage;
use super::typescript::TypeScriptLanguage;
use super::yaml::YamlLanguage;
use super::{Language, PackageFile, ResolvePackageError, ResolveTestOnlyError};
use crate::path_classification::PathClassifier;

/// Every language groma supports.
#[derive(Debug)]
pub(crate) struct Languages {
    languages: Vec<Box<dyn Language>>,
}

impl Languages {
    pub(crate) fn new(config: &Config, path_classifier: &PathClassifier) -> Self {
        Self {
            languages: vec![
                Box::new(RustLanguage::new(config)),
                Box::new(PythonLanguage::new(config, path_classifier)),
                Box::new(TypeScriptLanguage::new(config, path_classifier)),
                Box::new(CppLanguage::new(config, path_classifier)),
                Box::new(CLanguage::new(config, path_classifier)),
                Box::new(CMakeLanguage),
                Box::new(HtmlLanguage),
                Box::new(CssLanguage),
                Box::new(ShellLanguage),
                Box::new(JustLanguage),
                Box::new(TomlLanguage),
                Box::new(YamlLanguage),
            ],
        }
    }

    pub(crate) fn find_language_by_source_path(&self, path: &Utf8Path) -> Option<&dyn Language> {
        self.languages
            .iter()
            .map(AsRef::as_ref)
            .find(|language| language.is_source_file(path))
    }

    pub(crate) fn is_test_only(
        &mut self,
        vcs: &dyn VcsProvider,
        revision: &RevisionId,
        path: &Utf8Path,
    ) -> ErResult<bool, ResolveTestOnlyError> {
        self.languages
            .iter_mut()
            .find(|language| language.is_source_file(path))
            .map_or(Ok(false), |language| {
                language.is_test_only(vcs, revision, path)
            })
    }

    /// The package that owns `path`. A source file or manifest belongs to a package of its own
    /// language when there is one, so a directory can hold a package in each of several languages.
    pub(crate) fn resolve_owning_package(
        &mut self,
        vcs: &dyn VcsProvider,
        revision: &RevisionId,
        path: &Utf8Path,
    ) -> ErResult<Option<PackageFile>, ResolvePackageError> {
        let (own, others): (Vec<_>, Vec<_>) = self.languages.iter_mut().partition(|language| {
            language.is_source_file(path) || language.is_package_manifest(path)
        });
        for language in own.into_iter().chain(others) {
            let package_file = language.resolve_owning_package(vcs, revision, path)?;
            if package_file.is_some() {
                return Ok(package_file);
            }
        }
        Ok(None)
    }
}
