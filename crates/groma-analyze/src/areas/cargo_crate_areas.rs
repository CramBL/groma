use std::collections::HashMap;

use camino::{Utf8Component, Utf8Path, Utf8PathBuf};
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
        declared_targets: Vec<(Utf8PathBuf, CrateTarget)>,
    },
}

/// What a file owned by a crate is to Cargo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrateTarget {
    Example,
    Bench,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrateFile {
    pub area: Area,
    pub target: CrateTarget,
}

#[derive(Er)]
pub struct ResolveCrateAreaError {
    pub revision: RevisionId,
    pub path: Utf8PathBuf,
}

#[derive(Er)]
struct ReadDirectoryManifestError;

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

#[derive(Deserialize)]
#[serde(untagged)]
enum BuildScript {
    Path(String),
    Enabled(bool),
}

fn build_script_path(build: Option<&BuildScript>) -> Option<Utf8PathBuf> {
    let path = match build {
        Some(BuildScript::Path(path)) => Utf8Path::new(path),
        Some(BuildScript::Enabled(true)) | None => return Some(Utf8PathBuf::from("build.rs")),
        Some(BuildScript::Enabled(false)) => return None,
    };
    let mut relative = Utf8PathBuf::new();
    for component in path.components() {
        match component {
            Utf8Component::Normal(name) => relative.push(name),
            Utf8Component::CurDir => {}
            Utf8Component::ParentDir => {
                if !relative.pop() {
                    return None;
                }
            }
            Utf8Component::Prefix(_) | Utf8Component::RootDir => return None,
        }
    }
    Some(relative)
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
    fn paths(&self) -> Vec<(Utf8PathBuf, CrateTarget)> {
        let Self {
            package,
            lib,
            bin,
            example,
            test,
            bench,
        } = self;
        let build = package.as_ref().and_then(|package| package.build.as_ref());
        [
            (lib, CrateTarget::Other),
            (bin, CrateTarget::Other),
            (example, CrateTarget::Example),
            (test, CrateTarget::Other),
            (bench, CrateTarget::Bench),
        ]
        .into_iter()
        .flat_map(|(list, target)| {
            list.targets()
                .iter()
                .filter_map(move |DeclaredTarget { path }| Some((path.as_deref()?, target)))
        })
        .map(|(path, target)| (Utf8PathBuf::from(path.trim_start_matches("./")), target))
        .chain(build_script_path(build).map(|path| (path, CrateTarget::Other)))
        .collect()
    }
}

impl CargoCrateAreas {
    /// The crate that owns `path` and what the file is to Cargo, or `None` when no crate owns it.
    pub fn crate_file(
        &mut self,
        vcs: &impl VcsProvider,
        revision: &RevisionId,
        path: &Utf8Path,
    ) -> ErResult<Option<CrateFile>, ResolveCrateAreaError> {
        for directory in path.ancestors().skip(1) {
            match self
                .directory_manifest(vcs, revision, directory)
                .er(|()| (revision.clone(), path))?
            {
                DirectoryManifest::Absent => {}
                DirectoryManifest::WithoutPackage => return Ok(None),
                DirectoryManifest::Package {
                    crate_name,
                    declared_targets,
                } => {
                    return Ok(
                        owned_target(directory, path, &declared_targets).map(|target| CrateFile {
                            area: Area::Crate { crate_name },
                            target,
                        }),
                    );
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
    ) -> ErResult<DirectoryManifest, ReadDirectoryManifestError> {
        let cache_key = (revision.clone(), directory.to_owned());
        if let Some(directory_manifest) = self.manifest_by_directory.get(&cache_key) {
            return Ok(directory_manifest.clone());
        }
        let manifest_path = directory.join("Cargo.toml");
        let manifest = vcs.read_file_at(revision, &manifest_path).er(())?;
        let directory_manifest = match manifest {
            None => DirectoryManifest::Absent,
            Some(manifest) => match package_name(&manifest_path, &manifest) {
                Err(error) => {
                    tracing::warn!(
                        revision = revision.as_str(),
                        report = %error.er_report(),
                        "ignoring unreadable Cargo manifest for crate areas"
                    );
                    DirectoryManifest::WithoutPackage
                }
                Ok(None) => DirectoryManifest::WithoutPackage,
                Ok(Some(crate_name)) => DirectoryManifest::Package {
                    crate_name,
                    declared_targets: declared_targets(&manifest_path, &manifest)
                        .unwrap_or_else(|error| {
                            tracing::warn!(
                                revision = revision.as_str(),
                                report = %error.er_report(),
                                "ignoring unreadable Cargo targets for crate areas"
                            );
                            DeclaredTargets::default()
                        })
                        .paths(),
                },
            },
        };
        self.manifest_by_directory
            .insert(cache_key, directory_manifest.clone());
        Ok(directory_manifest)
    }
}

/// What `path` is to the package rooted at `package_directory`, or `None` when the package does
/// not build or test it.
///
/// A package directory also holds files that belong to the repository rather than to the crate:
/// CI workflows, scripts, documentation and root configuration. Cargo never builds those, so a
/// change to one is not a change to the crate. A file the manifest declares as a target is part
/// of the crate wherever it lives; only that file counts, not the rest of its directory.
fn owned_target(
    package_directory: &Utf8Path,
    path: &Utf8Path,
    declared_targets: &[(Utf8PathBuf, CrateTarget)],
) -> Option<CrateTarget> {
    let relative_path = path.strip_prefix(package_directory).ok()?.as_str();
    if let Some((_, target)) = declared_targets
        .iter()
        .find(|(declared, _)| declared.as_str() == relative_path)
    {
        return Some(*target);
    }
    let directory_target = [
        ("src", CrateTarget::Other),
        ("tests", CrateTarget::Other),
        ("examples", CrateTarget::Example),
        ("benches", CrateTarget::Bench),
    ]
    .into_iter()
    .find(|(directory, _)| {
        relative_path
            .strip_prefix(directory)
            .is_some_and(|rest| rest.starts_with('/'))
    })
    .map(|(_, target)| target);
    directory_target.or_else(|| (relative_path == "Cargo.toml").then_some(CrateTarget::Other))
}

#[derive(Er)]
struct ReadPackageNameError {
    manifest_path: Utf8PathBuf,
}

fn package_name(
    manifest_path: &Utf8Path,
    manifest: &[u8],
) -> ErResult<Option<String>, ReadPackageNameError> {
    let CargoManifest { package } = toml::from_slice(manifest).er(manifest_path)?;
    Ok(package.map(|CargoPackage { name }| name))
}

/// The target paths the manifest declares. An unreadable target section costs the declared paths
/// but not the crate itself, which `package_name` reads on its own.
#[derive(Er)]
struct ReadDeclaredTargetsError {
    manifest_path: Utf8PathBuf,
}

fn declared_targets(
    manifest_path: &Utf8Path,
    manifest: &[u8],
) -> ErResult<DeclaredTargets, ReadDeclaredTargetsError> {
    toml::from_slice(manifest).er(manifest_path)
}
