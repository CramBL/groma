use std::collections::HashMap;

use caliper_model::{Area, RevisionId};
use caliper_vcs::VcsProvider;
use camino::{Utf8Path, Utf8PathBuf};
use er::{Er, ErContextExt as _, ErResult};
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
                    return Ok(Some(Area::Crate { crate_name }));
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
