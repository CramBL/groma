use camino::{Utf8Path, Utf8PathBuf};
use er::{Er, ErContextExt as _, ErResult};
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use serde::Deserialize;

pub(super) const PYPROJECT: &str = "pyproject.toml";

/// What a `pyproject.toml` says about the project it belongs to.
#[derive(Debug)]
pub(super) struct ProjectManifest {
    /// The normalized project name. A file that only configures tools has none.
    pub(super) name: Option<String>,
    pub(super) workspace: Option<UvWorkspace>,
}

/// The projects a uv workspace mentions.
#[derive(Debug)]
pub(super) struct UvWorkspace {
    members: GlobSet,
}

#[derive(Er)]
pub(super) struct ReadProjectManifestFileError {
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

impl ProjectManifest {
    pub(super) fn parse(
        path: &Utf8Path,
        content: &[u8],
    ) -> ErResult<Self, ReadProjectManifestFileError> {
        let PyprojectToml {
            project,
            tool: Tools {
                uv: UvTable { workspace },
            },
        } = toml::from_slice(content).er(path)?;
        Ok(Self {
            name: project.map(|ProjectTable { name }| normalize_project_name(&name)),
            workspace: workspace
                .map(|UvWorkspaceTable { members }| UvWorkspace::new(&members))
                .transpose()
                .er(path)?,
        })
    }
}

impl UvWorkspace {
    fn new(members: &[String]) -> Result<Self, globset::Error> {
        let mut glob_set = GlobSetBuilder::new();
        for member in members {
            let member = member.trim_end_matches('/');
            let member = member.strip_prefix("./").unwrap_or(member);
            glob_set.add(GlobBuilder::new(member).literal_separator(true).build()?);
        }
        Ok(Self {
            members: glob_set.build()?,
        })
    }

    /// Whether the `members` patterns match a directory. One that `exclude` takes out again is
    /// still a project of its own.
    pub(super) fn matches_member_pattern(&self, relative_directory: &Utf8Path) -> bool {
        self.members.is_match(relative_directory)
    }
}

/// The name as the Python packaging specification normalizes it, so `My_Shapes` is `my-shapes`.
fn normalize_project_name(name: &str) -> String {
    name.split(['-', '_', '.'])
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
        .to_lowercase()
}
