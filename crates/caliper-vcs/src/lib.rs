mod git_vcs;
mod vcs_provider;

pub use git_vcs::{GitVcs, NonUtf8PathError, OpenRepositoryError};
pub use vcs_provider::{
    DefaultBranchRefError, DiffFilesError, ReadFileAtError, ResolveMergeBaseError,
    ResolveRevisionError, VcsProvider,
};
