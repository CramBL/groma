use std::collections::HashMap;

use camino::{Utf8Path, Utf8PathBuf};
use er::{Er, ErContextExt as _, ErResult};
use groma_model::{Area, RevisionId};
use groma_vcs::VcsProvider;
use serde::Deserialize;

#[derive(Debug, Default)]
pub struct CargoCrateAreas {
    manifest_by_directory: HashMap<(RevisionId, Utf8PathBuf), DirectoryManifest>,
}

#[derive(Clone, Debug)]
enum DirectoryManifest {
    Absent,
    WithoutPackage,
    Package { crate_name: String },
}

#[derive(Er)]
pub struct ResolveCrateAreaError {
    pub revision: RevisionId,
    pub path: Utf8PathBuf,
}

#[derive(Deserialize)]
struct CargoManifest {
    package: Option<CargoPackage>,
}

#[derive(Deserialize)]
struct CargoPackage {
    name: String,
}

impl CargoCrateAreas {
    pub fn area_of(
        &mut self,
        vcs: &impl VcsProvider,
        revision: &RevisionId,
        path: &Utf8Path,
    ) -> ErResult<Option<Area>, ResolveCrateAreaError> {
        for directory in path.ancestors().skip(1) {
            match self
                .directory_manifest(vcs, revision, directory)
                .er(|()| (revision.clone(), path))?
            {
                DirectoryManifest::Absent => {}
                DirectoryManifest::WithoutPackage => return Ok(None),
                DirectoryManifest::Package { crate_name } => {
                    return Ok(package_owns(directory, path).then_some(Area::Crate { crate_name }));
                }
            }
        }
        Ok(None)
    }

    fn directory_manifest(
        &mut self,
        vcs: &impl VcsProvider,
        revision: &RevisionId,
        directory: &Utf8Path,
    ) -> ErResult<DirectoryManifest, ResolveCrateAreaError> {
        let cache_key = (revision.clone(), directory.to_owned());
        if let Some(directory_manifest) = self.manifest_by_directory.get(&cache_key) {
            return Ok(directory_manifest.clone());
        }
        let manifest_path = directory.join("Cargo.toml");
        let directory_manifest = match vcs
            .read_file_at(revision, &manifest_path)
            .er(|()| (revision.clone(), &manifest_path))?
        {
            None => DirectoryManifest::Absent,
            Some(manifest) => match package_name(&manifest_path, &manifest) {
                None => DirectoryManifest::WithoutPackage,
                Some(crate_name) => DirectoryManifest::Package { crate_name },
            },
        };
        self.manifest_by_directory
            .insert(cache_key, directory_manifest.clone());
        Ok(directory_manifest)
    }
}

/// Whether `path` is part of the build or test surface of the package rooted at
/// `package_directory`.
///
/// A package directory also holds files that belong to the repository rather than to the crate:
/// CI workflows, scripts, documentation and root configuration. Cargo never builds those, so a
/// change to one is not a change to the crate. Target paths declared explicitly in the manifest,
/// such as a `[[bin]]` outside `src`, are not considered either.
fn package_owns(package_directory: &Utf8Path, path: &Utf8Path) -> bool {
    let Ok(relative_path) = path.strip_prefix(package_directory) else {
        return false;
    };
    let relative_path = relative_path.as_str();
    if ["src", "tests", "examples", "benches"]
        .iter()
        .any(|directory| {
            relative_path
                .strip_prefix(directory)
                .is_some_and(|rest| rest.starts_with('/'))
        })
    {
        return true;
    }
    matches!(relative_path, "Cargo.toml" | "build.rs")
}

fn package_name(manifest_path: &Utf8Path, manifest: &[u8]) -> Option<String> {
    let parsed = str::from_utf8(manifest)
        .ok()
        .and_then(|manifest| toml::from_str::<CargoManifest>(manifest).ok());
    let Some(CargoManifest { package }) = parsed else {
        tracing::warn!(%manifest_path, "ignoring unreadable Cargo manifest for crate areas");
        return None;
    };
    package.map(|CargoPackage { name }| name)
}
