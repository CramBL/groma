use caliper_model::{FileDiff, RevisionId};
use camino::{Utf8Path, Utf8PathBuf};
use er::{Er, ErResult};

pub trait VcsProvider: Send + Sync {
    fn default_branch_ref(&self) -> ErResult<String, DefaultBranchRefError>;

    fn resolve_revision(&self, revision: &str) -> ErResult<RevisionId, ResolveRevisionError>;

    fn resolve_merge_base(
        &self,
        base: &str,
        head: &str,
    ) -> ErResult<RevisionId, ResolveMergeBaseError>;

    fn diff_files(
        &self,
        base: &RevisionId,
        head: &RevisionId,
    ) -> ErResult<Vec<FileDiff>, DiffFilesError>;

    fn read_file_at(
        &self,
        revision: &RevisionId,
        path: &Utf8Path,
    ) -> ErResult<Option<Vec<u8>>, ReadFileAtError>;
}

#[derive(Er)]
pub struct DefaultBranchRefError {
    pub candidates: &'static [&'static str],
}

#[derive(Er)]
pub struct ResolveRevisionError {
    pub revision: String,
}

#[derive(Er)]
pub enum ResolveMergeBaseError {
    #[er(default)]
    Lookup {
        base: String,
        head: String,
    },
    NoCommonAncestor {
        base: String,
        head: String,
    },
}

#[derive(Er)]
pub struct DiffFilesError {
    pub base: RevisionId,
    pub head: RevisionId,
}

#[derive(Er)]
pub struct ReadFileAtError {
    pub revision: RevisionId,
    pub path: Utf8PathBuf,
}
