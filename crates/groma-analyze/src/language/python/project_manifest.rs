use camino::{Utf8Path, Utf8PathBuf};
use er::{Er, ErContextExt as _, ErResult};
use groma_model::{PackageLanguage, RevisionId};
use groma_vcs::VcsProvider;
use serde::Deserialize;

use crate::language::manifest_packages::{
    DirectoryPackage, ManifestFormat, ReadManifestError, WorkspaceMembers,
};

pub(super) const PYPROJECT: &str = "pyproject.toml";

/// Reads Python projects and uv workspaces from `pyproject.toml`.
#[derive(Debug, Default)]
pub(super) struct PythonManifestFormat;

#[derive(Er)]
struct ReadProjectManifestFileError {
    path: Utf8PathBuf,
}

#[derive(Deserialize)]
struct PyprojectToml {
    project: Option<ProjectTable>,
    #[serde(default)]
    tool: Tools,
}

#[derive(Deserialize)]
struct ProjectTable {
    name: String,
}

#[derive(Default, Deserialize)]
struct Tools {
    #[serde(default)]
    uv: UvTable,
}

#[derive(Default, Deserialize)]
struct UvTable {
    workspace: Option<UvWorkspaceTable>,
}

#[derive(Deserialize)]
struct UvWorkspaceTable {
    #[serde(default)]
    members: Vec<String>,
}

impl ManifestFormat for PythonManifestFormat {
    fn language(&self) -> PackageLanguage {
        PackageLanguage::Python
    }

    fn manifest_file_name(&self) -> &'static str {
        PYPROJECT
    }

    fn test_directory_names(&self) -> &'static [&'static str] {
        &["test", "tests"]
    }

    fn read_directory(
        &self,
        vcs: &dyn VcsProvider,
        revision: &RevisionId,
        directory: &Utf8Path,
    ) -> ErResult<Option<DirectoryPackage>, ReadManifestError> {
        let manifest_path = directory.join(PYPROJECT);
        Ok(vcs
            .read_file_at(revision, &manifest_path)
            .er(())?
            .and_then(|content| {
                parse_pyproject(&manifest_path, &content)
                    .inspect_err(|error| {
                        tracing::warn!(
                            revision = revision.as_str(),
                            report = %error.er_report(),
                            "ignoring unreadable Python project"
                        );
                    })
                    .ok()
            }))
    }
}

fn parse_pyproject(
    path: &Utf8Path,
    content: &[u8],
) -> ErResult<DirectoryPackage, ReadProjectManifestFileError> {
    let PyprojectToml {
        project,
        tool: Tools {
            uv: UvTable { workspace },
        },
    } = toml::from_slice(content).er(path)?;
    Ok(DirectoryPackage {
        name: project.map(|ProjectTable { name }| normalize_project_name(&name)),
        workspace: workspace
            // One that `exclude` takes out again is still a project of its own.
            .map(|UvWorkspaceTable { members }| WorkspaceMembers::from_inclusions(&members))
            .transpose()
            .er(path)?,
    })
}

/// The name as the Python packaging specification normalizes it, so `My_Shapes` is `my-shapes`.
fn normalize_project_name(name: &str) -> String {
    name.split(['-', '_', '.'])
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
        .to_lowercase()
}
