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
    Package {
        crate_name: String,
        declared_target_paths: Vec<Utf8PathBuf>,
    },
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

/// The target paths a manifest declares, each relative to the package directory.
#[derive(Default, Deserialize)]
struct DeclaredTargets {
    #[serde(default)]
    package: Option<DeclaredPackage>,
    #[serde(default)]
    lib: TargetList,
    #[serde(default)]
    bin: TargetList,
    #[serde(default)]
    example: TargetList,
    #[serde(default)]
    test: TargetList,
    #[serde(default)]
    bench: TargetList,
}

#[derive(Deserialize)]
struct DeclaredPackage {
    #[serde(default)]
    build: Option<BuildScript>,
}

/// `[package] build` is either a path to the build script or `false` to disable it.
#[derive(Deserialize)]
#[serde(untagged)]
enum BuildScript {
    Path(String),
    Disabled(serde::de::IgnoredAny),
}

#[derive(Deserialize)]
struct DeclaredTarget {
    #[serde(default)]
    path: Option<String>,
}

/// A manifest writes a single target as `[lib]` and several as `[[bin]]`.
#[derive(Deserialize)]
#[serde(untagged)]
enum TargetList {
    One(DeclaredTarget),
    Many(Vec<DeclaredTarget>),
}

impl Default for TargetList {
    fn default() -> Self {
        Self::Many(Vec::new())
    }
}

impl TargetList {
    fn targets(&self) -> &[DeclaredTarget] {
        match self {
            Self::One(target) => std::slice::from_ref(target),
            Self::Many(targets) => targets,
        }
    }
}

impl DeclaredTargets {
    fn paths(&self) -> Vec<Utf8PathBuf> {
        let Self {
            package,
            lib,
            bin,
            example,
            test,
            bench,
        } = self;
        let build_script = match package.as_ref().and_then(|package| package.build.as_ref()) {
            Some(BuildScript::Path(path)) => Some(path.as_str()),
            Some(BuildScript::Disabled(_)) | None => None,
        };
        let targets = [lib, bin, example, test, bench]
            .into_iter()
            .flat_map(TargetList::targets)
            .filter_map(|DeclaredTarget { path }| path.as_deref());
        build_script
            .into_iter()
            .chain(targets)
            .map(|path| Utf8PathBuf::from(path.trim_start_matches("./").to_owned()))
            .collect()
    }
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
                DirectoryManifest::Package {
                    crate_name,
                    declared_target_paths,
                } => {
                    return Ok(package_owns(directory, path, &declared_target_paths)
                        .then_some(Area::Crate { crate_name }));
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
                Some(crate_name) => DirectoryManifest::Package {
                    crate_name,
                    declared_target_paths: declared_target_paths(&manifest_path, &manifest),
                },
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
/// change to one is not a change to the crate. A file the manifest declares as a target is part
/// of the crate wherever it lives; only that file counts, not the rest of its directory.
fn package_owns(
    package_directory: &Utf8Path,
    path: &Utf8Path,
    declared_target_paths: &[Utf8PathBuf],
) -> bool {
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
    if matches!(relative_path, "Cargo.toml" | "build.rs") {
        return true;
    }
    declared_target_paths
        .iter()
        .any(|declared| declared.as_str() == relative_path)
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

/// The target paths the manifest declares. An unreadable target section costs the declared paths
/// but not the crate itself, which `package_name` reads on its own.
fn declared_target_paths(manifest_path: &Utf8Path, manifest: &[u8]) -> Vec<Utf8PathBuf> {
    let parsed = str::from_utf8(manifest)
        .ok()
        .and_then(|manifest| toml::from_str::<DeclaredTargets>(manifest).ok());
    let Some(declared_targets) = parsed else {
        tracing::warn!(%manifest_path, "ignoring unreadable Cargo targets for crate areas");
        return Vec::new();
    };
    declared_targets.paths()
}
