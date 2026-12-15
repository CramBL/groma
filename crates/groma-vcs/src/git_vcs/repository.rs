use camino::{Utf8Path, Utf8PathBuf};
use er::{Er, ErContextExt as _, ErResult, er_all, er_bail, er_until_ok};
use gix::ThreadSafeRepository;
use groma_model::{FileDiff, InvalidRevisionIdError, RevisionId};

use gix::bstr::ByteSlice as _;
use gix::validate::reference;

use super::file_diff::file_diffs_between;
use super::gh_stack::{GhStackParent, gh_stack_parent};
use crate::{
    BranchNameError, DefaultBranchRefError, DiffFilesError, ReadFileAtError, ResolveMergeBaseError,
    ResolveRevisionError, StackParent, StackParentError, StackParentSource, VcsProvider,
};

const DEFAULT_BRANCH_CANDIDATES: &[&str] = &["origin/HEAD", "main", "master"];

#[derive(Debug)]
pub struct GitVcs {
    repository: ThreadSafeRepository,
}

#[derive(Er)]
pub struct OpenRepositoryError {
    pub path: Utf8PathBuf,
}

impl GitVcs {
    pub fn discover(path: &Utf8Path) -> ErResult<Self, OpenRepositoryError> {
        let repository = gix::discover(path).er(path)?;
        Ok(Self {
            repository: repository.into_sync(),
        })
    }

    fn find_commit_id(
        repository: &gix::Repository,
        revision: &str,
    ) -> ErResult<gix::ObjectId, FindCommitError> {
        let error_context = |()| revision;
        let (revision_id, _) = er_until_ok!(
            error_context,
            [
                repository.rev_parse_single(revision),
                repository.rev_parse_single(format!("refs/remotes/origin/{revision}").as_str()),
            ]
        )?;
        let commit = revision_id
            .object()
            .er(error_context)?
            .peel_to_commit()
            .er(error_context)?;
        Ok(commit.id)
    }
}

impl VcsProvider for GitVcs {
    #[tracing::instrument(skip(self))]
    fn default_branch_ref(&self) -> ErResult<String, DefaultBranchRefError> {
        let repository = self.repository.to_thread_local();
        if let Some(origin_head) = repository
            .try_find_reference("refs/remotes/origin/HEAD")
            .er(DEFAULT_BRANCH_CANDIDATES)?
            && let Some(target) = origin_head.target().try_name()
        {
            return Ok(target.shorten().to_string());
        }
        for branch in ["main", "master"] {
            if repository
                .try_find_reference(branch)
                .er(DEFAULT_BRANCH_CANDIDATES)?
                .is_some()
            {
                return Ok(branch.to_owned());
            }
        }
        er_bail!(DEFAULT_BRANCH_CANDIDATES);
    }

    #[tracing::instrument(skip(self))]
    fn branch_name(&self, revision: &str) -> ErResult<Option<String>, BranchNameError> {
        if reference::name_partial(revision.as_bytes().as_bstr()).is_err() {
            return Ok(None);
        }

        let repository = self.repository.to_thread_local();
        let full_name = if revision == "HEAD" {
            repository.head_name().er(revision)?
        } else {
            repository
                .try_find_reference(revision)
                .er(revision)?
                .map(|reference| reference.name().to_owned())
        };
        Ok(full_name.and_then(|full_name| {
            full_name
                .as_bstr()
                .strip_prefix(b"refs/heads/")
                .map(|branch| branch.to_str_lossy().into_owned())
        }))
    }

    #[tracing::instrument(skip(self))]
    fn stack_parent(&self, branch: &str) -> ErResult<Option<StackParent>, StackParentError> {
        let repository = self.repository.to_thread_local();
        if let Some(GhStackParent {
            parent_branch,
            placement,
        }) = gh_stack_parent(repository.common_dir(), branch).er(branch)?
        {
            return Ok(Some(StackParent {
                branch: parent_branch,
                source: StackParentSource::GhStackMetadata,
                placement: Some(placement),
            }));
        }
        let gh_merge_base = repository.config_snapshot().plumbing().string_by(
            "branch",
            Some(branch.as_bytes().as_bstr()),
            "gh-merge-base",
        );
        Ok(gh_merge_base.map(|parent| StackParent {
            branch: parent.to_str_lossy().into_owned(),
            source: StackParentSource::GhMergeBaseConfig,
            placement: None,
        }))
    }

    #[tracing::instrument(skip(self))]
    fn resolve_revision(&self, revision: &str) -> ErResult<RevisionId, ResolveRevisionError> {
        let repository = self.repository.to_thread_local();
        let commit_id = Self::find_commit_id(&repository, revision).er(revision)?;
        revision_id(commit_id).er(revision)
    }

    #[tracing::instrument(skip(self))]
    fn resolve_merge_base(
        &self,
        base: &str,
        head: &str,
    ) -> ErResult<RevisionId, ResolveMergeBaseError> {
        let repository = self.repository.to_thread_local();
        let error_context = || ResolveMergeBaseError::lookup(base, head);
        let (base_commit, head_commit) = er_all!(
            error_context,
            [
                Self::find_commit_id(&repository, base),
                Self::find_commit_id(&repository, head),
            ]
        )?;

        match repository
            .merge_base(base_commit, head_commit)
            .er(error_context)?
        {
            Some(merge_base) => revision_id(merge_base.detach()).er(error_context),
            None => er_bail!(ResolveMergeBaseError::no_common_ancestor(base, head)),
        }
    }

    #[tracing::instrument(skip(self))]
    fn diff_files(
        &self,
        base: &RevisionId,
        head: &RevisionId,
    ) -> ErResult<Vec<FileDiff>, DiffFilesError> {
        let repository = self.repository.to_thread_local();
        let error_context = |()| (base.clone(), head.clone());
        let base_tree = commit_tree(&repository, base).er(error_context)?;
        let head_tree = commit_tree(&repository, head).er(error_context)?;
        file_diffs_between(&repository, &base_tree, &head_tree).er(error_context)
    }

    #[tracing::instrument(skip(self))]
    fn read_file_at(
        &self,
        revision: &RevisionId,
        path: &Utf8Path,
    ) -> ErResult<Option<Vec<u8>>, ReadFileAtError> {
        let repository = self.repository.to_thread_local();
        let error_context = |()| (revision.clone(), path);
        let tree = commit_tree(&repository, revision).er(error_context)?;
        let Some(entry) = tree
            .lookup_entry_by_path(path.as_std_path())
            .er(error_context)?
        else {
            return Ok(None);
        };
        if entry.mode().is_tree() {
            return Ok(None);
        }
        let blob = entry
            .object()
            .er(error_context)?
            .peel_to_kind(gix::object::Kind::Blob)
            .er(error_context)?;
        Ok(Some(blob.detach().data))
    }
}

#[derive(Er)]
pub(crate) struct FindCommitError {
    pub(crate) revision: String,
}

#[derive(Er)]
pub(crate) struct CommitTreeError {
    pub(crate) revision: RevisionId,
}

fn commit_tree<'repository>(
    repository: &'repository gix::Repository,
    revision: &RevisionId,
) -> ErResult<gix::Tree<'repository>, CommitTreeError> {
    let object_id =
        gix::ObjectId::from_hex(revision.as_str().as_bytes()).er(|()| revision.clone())?;
    repository
        .find_commit(object_id)
        .er(|()| revision.clone())?
        .tree()
        .er(|()| revision.clone())
}

fn revision_id(object_id: gix::ObjectId) -> Result<RevisionId, InvalidRevisionIdError> {
    RevisionId::try_from(object_id.to_hex().to_string())
}
