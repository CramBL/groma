use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use er::{Er, ErContextExt as _, ErResult};
use serde::Deserialize;

const SUPPORTED_SCHEMA_VERSION: u32 = 1;

#[derive(Deserialize)]
struct GhStackFile {
    #[serde(rename = "schemaVersion")]
    schema_version: u32,
    stacks: Vec<GhStack>,
}

#[derive(Deserialize)]
struct GhStack {
    trunk: GhStackTrunk,
    branches: Vec<GhStackBranch>,
}

#[derive(Deserialize)]
struct GhStackTrunk {
    branch: String,
}

#[derive(Deserialize)]
struct GhStackBranch {
    branch: String,
    #[serde(rename = "pullRequest")]
    pull_request: Option<GhStackPullRequest>,
}

#[derive(Deserialize)]
struct GhStackPullRequest {
    #[serde(default)]
    merged: bool,
}

#[derive(Er)]
pub(super) struct ReadGhStackParentError;

pub(super) fn gh_stack_parent(
    git_common_directory: &Path,
    branch: &str,
) -> ErResult<Option<String>, ReadGhStackParentError> {
    let metadata_path = git_common_directory.join("gh-stack");
    let metadata = match fs::read(&metadata_path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error).er(()),
    };
    let Ok(GhStackFile {
        schema_version,
        stacks,
    }) = serde_json::from_slice(&metadata)
    else {
        tracing::warn!(path = %metadata_path.display(), "ignoring unreadable gh-stack metadata");
        return Ok(None);
    };
    if schema_version != SUPPORTED_SCHEMA_VERSION {
        tracing::warn!(
            schema_version,
            "ignoring gh-stack metadata with unsupported schema version"
        );
        return Ok(None);
    }
    Ok(stacks.into_iter().find_map(|GhStack { trunk, branches }| {
        let position = branches
            .iter()
            .position(|stack_branch| stack_branch.branch == branch)?;
        let unmerged_parent = branches.into_iter().take(position).rev().find(
            |GhStackBranch {
                 branch: _,
                 pull_request,
             }| {
                !pull_request
                    .as_ref()
                    .is_some_and(|GhStackPullRequest { merged }| *merged)
            },
        );
        Some(unmerged_parent.map_or(
            trunk.branch,
            |GhStackBranch {
                 branch,
                 pull_request: _,
             }| branch,
        ))
    }))
}
