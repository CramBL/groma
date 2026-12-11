use std::collections::HashMap;

use camino::{Utf8Path, Utf8PathBuf};
use groma_model::{AttributePath, RevisionId};
use groma_vcs::VcsProvider;

use crate::ModuleDeclarations;

/// Resolves whether a Rust file is included through a `cfg(test)` `mod` declaration.
///
/// A module file is declared in a file whose directory is the module's directory or one of its
/// ancestors, so the lookup walks from the file's own directory up to the crate root and takes
/// the first file that declares the module.
#[derive(Debug)]
pub(super) struct ModuleGateResolver {
    test_attributes: Vec<AttributePath>,
    declarations: HashMap<(String, Utf8PathBuf), Option<ModuleDeclarations>>,
    manifests: HashMap<(String, Utf8PathBuf), bool>,
}

impl ModuleGateResolver {
    pub(super) fn new(test_attributes: Vec<AttributePath>) -> Self {
        Self {
            test_attributes,
            declarations: HashMap::new(),
            manifests: HashMap::new(),
        }
    }

    pub(super) fn test_only(
        &mut self,
        vcs: &impl VcsProvider,
        revision: &RevisionId,
        path: &Utf8Path,
    ) -> bool {
        let Some(module_name) = module_name(path) else {
            return false;
        };
        let Some(directory) = path.parent() else {
            return false;
        };
        for ancestor in directory.ancestors() {
            for candidate in declaring_files(ancestor, directory, path) {
                if let Some(declarations) = self.declarations_at(vcs, revision, &candidate)
                    && let Some(test_only) = declarations.test_only(module_name)
                {
                    return test_only;
                }
            }
            if self.has_manifest(vcs, revision, ancestor) {
                break;
            }
        }
        false
    }

    fn declarations_at(
        &mut self,
        vcs: &impl VcsProvider,
        revision: &RevisionId,
        path: &Utf8Path,
    ) -> Option<&ModuleDeclarations> {
        let key = (revision.as_str().to_owned(), path.to_owned());
        let test_attributes = &self.test_attributes;
        let declarations = self.declarations.entry(key).or_insert_with(|| {
            let source = vcs.read_file_at(revision, path).ok()??;
            ModuleDeclarations::parse(&source, test_attributes)
        });
        declarations.as_ref()
    }

    fn has_manifest(
        &mut self,
        vcs: &impl VcsProvider,
        revision: &RevisionId,
        directory: &Utf8Path,
    ) -> bool {
        let key = (revision.as_str().to_owned(), directory.to_owned());
        *self.manifests.entry(key).or_insert_with(|| {
            vcs.read_file_at(revision, &directory.join("Cargo.toml"))
                .is_ok_and(|content| content.is_some())
        })
    }
}

/// The module a file defines: its file stem, or its directory for `mod.rs`. Crate roots are
/// not declared by a `mod` item.
fn module_name(path: &Utf8Path) -> Option<&str> {
    if path.extension() != Some("rs") {
        return None;
    }
    match path.file_name()? {
        "lib.rs" | "main.rs" => None,
        "mod.rs" => path.parent()?.file_name(),
        file_name => path.file_stem().or(Some(file_name)),
    }
}

/// Files in `ancestor` that can declare a module whose directory is `directory`.
fn declaring_files(ancestor: &Utf8Path, directory: &Utf8Path, path: &Utf8Path) -> Vec<Utf8PathBuf> {
    let mut candidates = vec![
        ancestor.join("lib.rs"),
        ancestor.join("main.rs"),
        ancestor.join("mod.rs"),
    ];
    if let Ok(relative) = directory.strip_prefix(ancestor)
        && let Some(child) = relative.components().next()
    {
        candidates.push(ancestor.join(format!("{}.rs", child.as_str())));
    }
    candidates.retain(|candidate| candidate != path);
    candidates
}
