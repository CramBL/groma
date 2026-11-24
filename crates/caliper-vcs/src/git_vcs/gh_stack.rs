use std::fs;
use std::io::ErrorKind;
use std::num::NonZeroU32;
use std::path::Path;

use er::{Er, ErContextExt as _, ErResult};
use serde::Deserialize;

use crate::StackPlacement;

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

pub(super) struct GhStackParent {
    pub(super) parent_branch: String,
    pub(super) placement: StackPlacement,
}

pub(super) fn gh_stack_parent(
    git_common_directory: &Path,
    branch: &str,
) -> ErResult<Option<GhStackParent>, ReadGhStackParentError> {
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
    Ok(stacks
        .into_iter()
        .find_map(|stack| stack_parent_within(stack, branch)))
}

fn stack_parent_within(
    GhStack { trunk, branches }: GhStack,
    branch: &str,
) -> Option<GhStackParent> {
    let unmerged_branches: Vec<String> = branches
        .into_iter()
        .filter(
            |GhStackBranch {
                 branch: _,
                 pull_request,
             }| {
                !pull_request
                    .as_ref()
                    .is_some_and(|GhStackPullRequest { merged }| *merged)
            },
        )
        .map(
            |GhStackBranch {
                 branch,
                 pull_request: _,
             }| branch,
        )
        .collect();
    let index = unmerged_branches
        .iter()
        .position(|unmerged| unmerged == branch)?;
    let position = NonZeroU32::MIN.saturating_add(u32::try_from(index).ok()?);
    let size = NonZeroU32::new(u32::try_from(unmerged_branches.len()).ok()?)?;
    let GhStackTrunk {
        branch: trunk_branch,
    } = trunk;
    let parent_branch = index
        .checked_sub(1)
        .and_then(|parent_index| unmerged_branches.get(parent_index).cloned())
        .unwrap_or_else(|| trunk_branch.clone());
    Some(GhStackParent {
        parent_branch,
        placement: StackPlacement {
            position,
            size,
            trunk_branch,
        },
    })
}
