use caliper_model::BaseRefSource;
use er::{Er, ErContextExt as _, ErResult};

use crate::{StackParent, StackParentSource, StackPlacement, VcsProvider};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BaseRef {
    pub reference: String,
    pub source: BaseRefSource,
    pub stack_placement: Option<StackPlacement>,
}

#[derive(Er)]
pub struct ResolveBaseRefError {
    pub head: String,
}

#[tracing::instrument(skip(vcs))]
pub fn resolve_base_ref(
    vcs: &impl VcsProvider,
    explicit_base: Option<String>,
    head: &str,
) -> ErResult<BaseRef, ResolveBaseRefError> {
    if let Some(reference) = explicit_base {
        return Ok(BaseRef {
            reference,
            source: BaseRefSource::Explicit,
            stack_placement: None,
        });
    }
    if let Some(head_branch) = vcs.branch_name(head).er(head)?
        && let Some(StackParent {
            branch,
            source,
            placement,
        }) = vcs.stack_parent(&head_branch).er(head)?
    {
        let source = match source {
            StackParentSource::GhStackMetadata => BaseRefSource::GhStackMetadata,
            StackParentSource::GhMergeBaseConfig => BaseRefSource::GhMergeBaseConfig,
        };
        return Ok(BaseRef {
            reference: branch,
            source,
            stack_placement: placement,
        });
    }
    Ok(BaseRef {
        reference: vcs.default_branch_ref().er(head)?,
        source: BaseRefSource::DefaultBranch,
        stack_placement: None,
    })
}
