use std::collections::HashMap;

use camino::{Utf8Component, Utf8Path, Utf8PathBuf};
use er::{Er, ErContextExt as _, ErResult};
use groma_model::{Area, PackageLanguage, RevisionId};
use groma_vcs::VcsProvider;
use serde::Deserialize;

use crate::language::{PackageFile, PackageTarget, ResolvePackageError};

#[derive(Debug, Default)]
pub(super) struct CargoPackages {
    manifest_by_directory: HashMap<(RevisionId, Utf8PathBuf), DirectoryManifest>,
}

#[derive(Clone, Debug)]
enum DirectoryManifest {
    Absent,
    WithoutPackage,
    Package {
        crate_name: String,
        declared_targets: Vec<(DeclaredPath, PackageTarget)>,
    },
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
    /// Cargo rejects any other shape; swallowing it here costs the build script, not the targets.
    Other(serde::de::IgnoredAny),
}

impl BuildScript {
    fn path(&self, manifest_path: &Utf8Path) -> Option<DeclaredPath> {
        match self {
            Self::Path(path) => DeclaredPath::new(manifest_path, path),
            Self::Enabled(true) => Some(DeclaredPath::build_script()),
            Self::Enabled(false) | Self::Other(_) => None,
        }
    }
}

/// A path a manifest declares, resolved against the package directory: relative, inside the
/// package, and spelled the way a repository spells it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct DeclaredPath(Utf8PathBuf);

impl DeclaredPath {
    fn build_script() -> Self {
        Self(Utf8PathBuf::from("build.rs"))
    }

    fn new(manifest_path: &Utf8Path, declared: &str) -> Option<Self> {
        let mut components: Vec<&str> = Vec::new();
        for component in Utf8Path::new(declared).components() {
            match component {
                Utf8Component::Normal(name) => components.push(name),
                Utf8Component::CurDir => {}
                Utf8Component::ParentDir => {
                    if components.pop().is_none() {
                        tracing::debug!(
                            %manifest_path,
                            declared,
                            "ignoring a declared path that leaves the package directory"
                        );
                        return None;
                    }
                }
                Utf8Component::Prefix(_) | Utf8Component::RootDir => {
                    tracing::debug!(%manifest_path, declared, "ignoring an absolute declared path");
                    return None;
                }
            }
        }
        if components.is_empty() {
            tracing::debug!(%manifest_path, declared, "ignoring a declared path that names no file");
            return None;
        }
        // `Utf8PathBuf::push` writes the platform separator, which no repository path uses.
        Some(Self(Utf8PathBuf::from(components.join("/"))))
    }

    fn as_path(&self) -> &Utf8Path {
        &self.0
    }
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
    fn paths(&self, manifest_path: &Utf8Path) -> Vec<(DeclaredPath, PackageTarget)> {
        let Self {
            package,
            lib,
            bin,
            example,
            test,
            bench,
        } = self;
        let build = package.as_ref().and_then(|package| package.build.as_ref());
        let build_script = match build {
            Some(build) => build.path(manifest_path),
            None => Some(DeclaredPath::build_script()),
        };
        // `owned_target` takes the first match, so the build script comes before a target it also is.
        build_script
            .map(|path| (path, PackageTarget::Other))
            .into_iter()
            .chain(
                [
                    (lib, PackageTarget::Other),
                    (bin, PackageTarget::Other),
                    (example, PackageTarget::Example),
                    (test, PackageTarget::Other),
                    (bench, PackageTarget::Bench),
                ]
                .into_iter()
                .flat_map(|(list, target)| {
                    list.targets()
                        .iter()
                        .filter_map(move |DeclaredTarget { path }| Some((path.as_deref()?, target)))
                })
                .filter_map(|(path, target)| {
                    Some((DeclaredPath::new(manifest_path, path)?, target))
                }),
            )
            .collect()
    }
}

impl CargoPackages {
    /// The crate that owns `path` and what the file is to Cargo, or `None` when no crate owns it.
    pub(super) fn resolve_owning_package(
        &mut self,
        vcs: &dyn VcsProvider,
        revision: &RevisionId,
        path: &Utf8Path,
    ) -> ErResult<Option<PackageFile>, ResolvePackageError> {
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
                        owned_target(directory, path, &declared_targets).map(|target| {
                            PackageFile {
                                area: Area::Package {
                                    language: PackageLanguage::Rust,
                                    name: crate_name,
                                },
                                target,
                            }
                        }),
                    );
                }
            }
        }
        Ok(None)
    }

    fn directory_manifest(
        &mut self,
        vcs: &dyn VcsProvider,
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
                        .paths(&manifest_path),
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
/// of the crate wherever it lives inside the package; only that file counts, not the rest of its
/// directory.
fn owned_target(
    package_directory: &Utf8Path,
    path: &Utf8Path,
    declared_targets: &[(DeclaredPath, PackageTarget)],
) -> Option<PackageTarget> {
    let relative_path = path.strip_prefix(package_directory).ok()?;
    if let Some((_, target)) = declared_targets.iter().find(|(declared, _)| {
        declared
            .as_path()
            .components()
            .eq(relative_path.components())
    }) {
        return Some(*target);
    }
    let mut components = relative_path.components();
    let first = components.next();
    let has_more = components.next().is_some();
    let directory_target = [
        ("src", PackageTarget::Other),
        ("tests", PackageTarget::Other),
        ("examples", PackageTarget::Example),
        ("benches", PackageTarget::Bench),
    ]
    .into_iter()
    .find(|(directory, _)| first == Some(Utf8Component::Normal(directory)) && has_more)
    .map(|(_, target)| target);
    directory_target.or_else(|| {
        (first == Some(Utf8Component::Normal("Cargo.toml")) && !has_more)
            .then_some(PackageTarget::Other)
    })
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

#[cfg(test)]
mod tests {
    use indoc::indoc;
    use rstest::rstest;

    use super::{
        DeclaredPath, DeclaredTargets, PackageTarget, Utf8Path, Utf8PathBuf, owned_target,
    };

    #[rstest]
    #[case("build.rs", "build.rs")]
    #[case("./build.rs", "build.rs")]
    #[case("tools/../generate.rs", "generate.rs")]
    #[case("tools/./deep//generate.rs", "tools/deep/generate.rs")]
    #[case("generate.rs/", "generate.rs")]
    fn declared_path_redundant_segments_normalises_within_package(
        #[case] declared: &str,
        #[case] expected: &str,
    ) {
        // Arrange
        let manifest_path = Utf8Path::new("crates/probe/Cargo.toml");

        // Act
        let resolved = DeclaredPath::new(manifest_path, declared);

        // Assert
        assert_eq!(
            resolved.as_ref().map(DeclaredPath::as_path),
            Some(Utf8Path::new(expected))
        );
    }

    #[rstest]
    #[case("../shared/build.rs")]
    #[case("tools/../../generate.rs")]
    #[case("/opt/build.rs")]
    fn declared_path_outside_package_is_dropped(#[case] declared: &str) {
        let manifest_path = Utf8Path::new("crates/probe/Cargo.toml");
        let resolved = DeclaredPath::new(manifest_path, declared);

        assert_eq!(resolved, None);
    }

    #[rstest]
    #[case("")]
    #[case(".")]
    #[case("./")]
    #[case("tools/..")]
    fn declared_path_without_a_file_name_is_dropped(#[case] declared: &str) {
        let manifest_path = Utf8Path::new("crates/probe/Cargo.toml");
        let resolved = DeclaredPath::new(manifest_path, declared);

        assert_eq!(resolved, None);
    }

    #[rstest]
    #[case::omitted(indoc! {r#"
        [package]
        name = "probe"
    "#})]
    #[case::enabled(indoc! {r#"
        [package]
        name = "probe"
        build = true
    "#})]
    #[case::explicit(indoc! {r#"
        [package]
        name = "probe"
        build = "build.rs"
    "#})]
    fn declared_targets_default_build_script_declares_build_rs(#[case] manifest: &str) {
        // Arrange
        let manifest_path = Utf8Path::new("crates/probe/Cargo.toml");

        // Act
        let declared_targets = toml::from_str::<DeclaredTargets>(manifest)
            .expect("the manifest declares its targets")
            .paths(manifest_path);

        // Assert
        assert_eq!(
            declared_targets,
            vec![(DeclaredPath::build_script(), PackageTarget::Other)]
        );
    }

    #[test]
    fn declared_targets_disabled_build_script_declares_nothing() {
        // Arrange
        let manifest = indoc! {r#"
            [package]
            name = "probe"
            build = false
        "#};
        let manifest_path = Utf8Path::new("crates/probe/Cargo.toml");

        // Act
        let declared_targets = toml::from_str::<DeclaredTargets>(manifest)
            .expect("the manifest declares its targets")
            .paths(manifest_path);

        // Assert
        assert_eq!(declared_targets, Vec::new());
    }

    #[test]
    fn declared_targets_custom_build_script_declares_resolved_path() {
        // Arrange
        let manifest = indoc! {r#"
            [package]
            name = "probe"
            build = "tools/../generate.rs"
        "#};
        let manifest_path = Utf8Path::new("crates/probe/Cargo.toml");

        // Act
        let declared_targets = toml::from_str::<DeclaredTargets>(manifest)
            .expect("the manifest declares its targets")
            .paths(manifest_path);

        // Assert
        assert_eq!(
            declared_targets,
            vec![(
                DeclaredPath(Utf8PathBuf::from("generate.rs")),
                PackageTarget::Other
            )]
        );
    }

    #[test]
    fn declared_targets_unknown_build_field_keeps_other_targets() {
        // Arrange
        let manifest = indoc! {r#"
            [package]
            name = "probe"
            build = 1

            [[bin]]
            name = "probe-bin"
            path = "bin/main.rs"
        "#};
        let manifest_path = Utf8Path::new("crates/probe/Cargo.toml");

        // Act
        let declared_targets = toml::from_str::<DeclaredTargets>(manifest)
            .expect("the manifest declares its targets")
            .paths(manifest_path);

        // Assert
        assert_eq!(
            declared_targets,
            vec![(
                DeclaredPath(Utf8PathBuf::from("bin/main.rs")),
                PackageTarget::Other
            )]
        );
    }

    #[test]
    fn declared_targets_build_script_precedes_matching_target() {
        // Arrange
        let manifest = indoc! {r#"
            [package]
            name = "probe"
            build = "examples/demo.rs"

            [[example]]
            name = "demo"
            path = "examples/demo.rs"
        "#};
        let manifest_path = Utf8Path::new("crates/probe/Cargo.toml");

        // Act
        let declared_targets = toml::from_str::<DeclaredTargets>(manifest)
            .expect("the manifest declares its targets")
            .paths(manifest_path);

        // Assert
        assert_eq!(
            declared_targets,
            vec![
                (
                    DeclaredPath(Utf8PathBuf::from("examples/demo.rs")),
                    PackageTarget::Other
                ),
                (
                    DeclaredPath(Utf8PathBuf::from("examples/demo.rs")),
                    PackageTarget::Example
                ),
            ]
        );
    }

    #[rstest]
    #[case("src", PackageTarget::Other)]
    #[case("tests", PackageTarget::Other)]
    #[case("examples", PackageTarget::Example)]
    #[case("benches", PackageTarget::Bench)]
    fn owned_target_file_in_target_directory_is_owned(
        #[case] directory: &str,
        #[case] expected: PackageTarget,
    ) {
        let package_directory = Utf8Path::new("crates/probe");
        let path = package_directory.join(directory).join("main.rs");
        let target = owned_target(package_directory, &path, &[]);

        assert_eq!(target, Some(expected));
    }

    #[test]
    fn owned_target_declared_path_outside_target_directories_is_owned() {
        // Arrange
        let package_directory = Utf8Path::new("crates/probe");
        let path = Utf8Path::new("crates/probe/fuzz/parse.rs");
        let declared_targets = [(
            DeclaredPath(Utf8PathBuf::from("fuzz/parse.rs")),
            PackageTarget::Other,
        )];

        // Act
        let target = owned_target(package_directory, path, &declared_targets);

        // Assert
        assert_eq!(target, Some(PackageTarget::Other));
    }

    #[test]
    fn owned_target_file_beside_declared_path_is_not_owned() {
        // Arrange
        let package_directory = Utf8Path::new("crates/probe");
        let path = Utf8Path::new("crates/probe/fuzz/helper.rs");
        let declared_targets = [(
            DeclaredPath(Utf8PathBuf::from("fuzz/parse.rs")),
            PackageTarget::Other,
        )];

        // Act
        let target = owned_target(package_directory, path, &declared_targets);

        // Assert
        assert_eq!(target, None);
    }

    #[test]
    fn owned_target_declared_path_wins_over_its_directory() {
        // Arrange
        let package_directory = Utf8Path::new("crates/probe");
        let path = Utf8Path::new("crates/probe/src/demo.rs");
        let declared_targets = [(
            DeclaredPath(Utf8PathBuf::from("src/demo.rs")),
            PackageTarget::Example,
        )];

        // Act
        let target = owned_target(package_directory, path, &declared_targets);

        // Assert
        assert_eq!(target, Some(PackageTarget::Example));
    }

    #[test]
    fn owned_target_two_matching_declarations_uses_the_first() {
        // Arrange
        let package_directory = Utf8Path::new("crates/probe");
        let path = Utf8Path::new("crates/probe/examples/demo.rs");
        let declared_targets = [
            (
                DeclaredPath(Utf8PathBuf::from("examples/demo.rs")),
                PackageTarget::Other,
            ),
            (
                DeclaredPath(Utf8PathBuf::from("examples/demo.rs")),
                PackageTarget::Example,
            ),
        ];

        // Act
        let target = owned_target(package_directory, path, &declared_targets);

        // Assert
        assert_eq!(target, Some(PackageTarget::Other));
    }

    #[test]
    fn owned_target_manifest_is_owned() {
        let package_directory = Utf8Path::new("crates/probe");
        let path = Utf8Path::new("crates/probe/Cargo.toml");
        let target = owned_target(package_directory, path, &[]);

        assert_eq!(target, Some(PackageTarget::Other));
    }

    #[test]
    fn owned_target_undeclared_build_script_is_not_owned() {
        let package_directory = Utf8Path::new("crates/probe");
        let path = Utf8Path::new("crates/probe/build.rs");
        let target = owned_target(package_directory, path, &[]);

        assert_eq!(target, None);
    }

    #[test]
    fn owned_target_target_directory_itself_is_not_owned() {
        let package_directory = Utf8Path::new("crates/probe");
        let path = Utf8Path::new("crates/probe/src");
        let target = owned_target(package_directory, path, &[]);

        assert_eq!(target, None);
    }

    #[test]
    fn owned_target_lookalike_directory_is_not_owned() {
        let package_directory = Utf8Path::new("crates/probe");
        let path = Utf8Path::new("crates/probe/srcs/lib.rs");
        let target = owned_target(package_directory, path, &[]);

        assert_eq!(target, None);
    }

    #[test]
    fn owned_target_path_outside_package_is_not_owned() {
        let package_directory = Utf8Path::new("crates/probe");
        let path = Utf8Path::new("crates/other/src/lib.rs");
        let target = owned_target(package_directory, path, &[]);

        assert_eq!(target, None);
    }

    #[test]
    fn owned_target_package_directory_itself_is_not_owned() {
        let package_directory = Utf8Path::new("crates/probe");
        let path = Utf8Path::new("crates/probe");
        let target = owned_target(package_directory, path, &[]);

        assert_eq!(target, None);
    }
}
