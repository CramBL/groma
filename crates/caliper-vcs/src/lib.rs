mod base_ref;
mod git_vcs;
mod vcs_provider;

pub use base_ref::{BaseRef, ResolveBaseRefError, resolve_base_ref};
pub use git_vcs::{GitVcs, NonUtf8PathError, OpenRepositoryError};
pub use vcs_provider::{
    BranchNameError, DefaultBranchRefError, DiffFilesError, ReadFileAtError, ResolveMergeBaseError,
    ResolveRevisionError, StackParent, StackParentError, StackParentSource, StackPlacement,
    VcsProvider,
};
