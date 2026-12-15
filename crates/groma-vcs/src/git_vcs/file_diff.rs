use std::num::NonZeroU32;

use camino::Utf8PathBuf;
use er::{Er, ErContextExt as _, ErResult, ErResultExt as _};
use gix::bstr::{BString, ByteSlice as _};
use gix::diff::blob::platform::prepare_diff::Operation;
use gix::diff::blob::{Algorithm, Diff, Hunk, InternedInput, ResourceKind};
use gix::diff::tree_with_rewrites::Change;
use gix::object::tree::{EntryKind, EntryMode};
use groma_model::{DiffContent, FileChange, FileDiff, LineNumber};

#[derive(Er)]
pub(super) struct FileDiffsBetweenError;

pub(super) fn file_diffs_between(
    repository: &gix::Repository,
    base_tree: &gix::Tree<'_>,
    head_tree: &gix::Tree<'_>,
) -> ErResult<Vec<FileDiff>, FileDiffsBetweenError> {
    let changes = repository
        .diff_tree_to_tree(base_tree, head_tree, None)
        .er(())?;
    let mut resource_cache = repository.diff_resource_cache_for_tree_diff().er(())?;
    let mut file_diffs = Vec::with_capacity(changes.len());
    for blob_change in changes.into_iter().filter_map(BlobChange::from_tree_change) {
        file_diffs.push(file_diff(repository, &mut resource_cache, blob_change).er(())?);
        resource_cache.clear_resource_cache_keep_allocation();
    }
    Ok(file_diffs)
}

struct BlobSide {
    path: BString,
    id: gix::ObjectId,
    kind: EntryKind,
}

enum BlobChange {
    Added { head: BlobSide },
    Deleted { base: BlobSide },
    Modified { base: BlobSide, head: BlobSide },
    Renamed { base: BlobSide, head: BlobSide },
}

impl BlobChange {
    fn from_tree_change(change: Change) -> Option<Self> {
        let (base, head) = match change {
            Change::Addition {
                location,
                relation: _,
                entry_mode,
                id,
            } => (None, blob_side(location, id, entry_mode)),
            Change::Deletion {
                location,
                relation: _,
                entry_mode,
                id,
            } => (blob_side(location, id, entry_mode), None),
            Change::Modification {
                location,
                previous_entry_mode,
                previous_id,
                entry_mode,
                id,
            } => (
                blob_side(location.clone(), previous_id, previous_entry_mode),
                blob_side(location, id, entry_mode),
            ),
            Change::Rewrite {
                source_location,
                source_entry_mode,
                source_relation: _,
                source_id,
                similarity: _,
                entry_mode,
                id,
                location,
                relation: _,
                copy,
            } => (
                blob_side(source_location, source_id, source_entry_mode)
                    .filter(|_source_side| !copy),
                blob_side(location, id, entry_mode),
            ),
        };
        match (base, head) {
            (None, None) => None,
            (None, Some(head)) => Some(Self::Added { head }),
            (Some(base), None) => Some(Self::Deleted { base }),
            (Some(base), Some(head)) if base.path == head.path => {
                Some(Self::Modified { base, head })
            }
            (Some(base), Some(head)) => Some(Self::Renamed { base, head }),
        }
    }

    fn sides(&self) -> (Option<&BlobSide>, Option<&BlobSide>) {
        match self {
            Self::Added { head } => (None, Some(head)),
            Self::Deleted { base } => (Some(base), None),
            Self::Modified { base, head } | Self::Renamed { base, head } => {
                (Some(base), Some(head))
            }
        }
    }

    fn primary_side(&self) -> &BlobSide {
        match self {
            Self::Added { head }
            | Self::Modified { base: _, head }
            | Self::Renamed { base: _, head } => head,
            Self::Deleted { base } => base,
        }
    }
}

fn blob_side(path: BString, id: gix::ObjectId, mode: EntryMode) -> Option<BlobSide> {
    let kind = mode.kind();
    match kind {
        EntryKind::Blob | EntryKind::BlobExecutable | EntryKind::Link => {
            Some(BlobSide { path, id, kind })
        }
        EntryKind::Tree | EntryKind::Commit => None,
    }
}

#[derive(Er)]
pub(super) enum FileDiffError {
    Resource { side: ResourceKind, path: String },
    Prepare { path: String },
    Path,
}

fn file_diff(
    repository: &gix::Repository,
    resource_cache: &mut gix::diff::blob::Platform,
    blob_change: BlobChange,
) -> ErResult<FileDiff, FileDiffError> {
    let (base, head) = blob_change.sides();
    for (side, resource_kind) in [
        (base, ResourceKind::OldOrSource),
        (head, ResourceKind::NewOrDestination),
    ] {
        let BlobSide { path, id: _, kind } = side.unwrap_or_else(|| blob_change.primary_side());
        let id = side.map(
            |BlobSide {
                 path: _,
                 id,
                 kind: _,
             }| *id,
        );
        resource_cache
            .set_resource(
                id,
                *kind,
                path.as_bstr(),
                resource_kind,
                &repository.objects,
            )
            .er(|| FileDiffError::resource(resource_kind, path.to_str_lossy().into_owned()))?;
    }

    let outcome = resource_cache.prepare_diff().er(|| {
        FileDiffError::prepare(blob_change.primary_side().path.to_str_lossy().into_owned())
    })?;
    let content = match outcome.operation {
        Operation::InternalDiff { algorithm, change } => {
            text_content(algorithm, change.patch_data())
        }
        Operation::ExternalCommand { command: _, change } => {
            text_content(Algorithm::Myers, change.patch_data())
        }
        Operation::SourceOrDestinationIsBinary => DiffContent::Binary,
        Operation::NeitherExists => text_content(Algorithm::Myers, (&[], &[])),
    };

    let change = file_change(blob_change).er(FileDiffError::path)?;
    Ok(FileDiff { change, content })
}

fn text_content(algorithm: Algorithm, (base_text, head_text): (&[u8], &[u8])) -> DiffContent {
    let input = InternedInput::new(base_text, head_text);
    let diff = Diff::compute(algorithm, &input);
    let line_number = |index: u32| LineNumber(NonZeroU32::MIN.saturating_add(index));
    let mut deleted_base_lines = Vec::new();
    let mut added_head_lines = Vec::new();
    for Hunk { before, after } in diff.hunks() {
        deleted_base_lines.extend(before.map(line_number));
        added_head_lines.extend(after.map(line_number));
    }
    DiffContent::Text {
        deleted_base_lines,
        added_head_lines,
    }
}

#[derive(Er)]
pub struct NonUtf8PathError {
    pub lossy_path: String,
}

fn file_change(blob_change: BlobChange) -> ErResult<FileChange, NonUtf8PathError> {
    let utf8_path = |BlobSide {
                         path,
                         id: _,
                         kind: _,
                     }: BlobSide| {
        String::from_utf8(path.into())
            .map(Utf8PathBuf::from)
            .er_with(|error| String::from_utf8_lossy(error.as_bytes()).into_owned())
    };
    Ok(match blob_change {
        BlobChange::Added { head } => FileChange::Added {
            head_path: utf8_path(head)?,
        },
        BlobChange::Deleted { base } => FileChange::Deleted {
            base_path: utf8_path(base)?,
        },
        BlobChange::Modified { base: _, head } => FileChange::Modified {
            path: utf8_path(head)?,
        },
        BlobChange::Renamed { base, head } => FileChange::Renamed {
            base_path: utf8_path(base)?,
            head_path: utf8_path(head)?,
        },
    })
}
