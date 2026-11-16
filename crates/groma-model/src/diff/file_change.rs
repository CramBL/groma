use camino::{Utf8Path, Utf8PathBuf};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FileChange {
    Added {
        head_path: Utf8PathBuf,
    },
    Deleted {
        base_path: Utf8PathBuf,
    },
    Modified {
        path: Utf8PathBuf,
    },
    Renamed {
        base_path: Utf8PathBuf,
        head_path: Utf8PathBuf,
    },
}

impl FileChange {
    #[must_use]
    pub fn base_path(&self) -> Option<&Utf8Path> {
        match self {
            Self::Added { head_path: _ } => None,
            Self::Deleted { base_path }
            | Self::Renamed {
                base_path,
                head_path: _,
            } => Some(base_path),
            Self::Modified { path } => Some(path),
        }
    }

    #[must_use]
    pub fn head_path(&self) -> Option<&Utf8Path> {
        match self {
            Self::Deleted { base_path: _ } => None,
            Self::Added { head_path }
            | Self::Renamed {
                base_path: _,
                head_path,
            } => Some(head_path),
            Self::Modified { path } => Some(path),
        }
    }

    #[must_use]
    pub fn current_path(&self) -> &Utf8Path {
        match self {
            Self::Added { head_path }
            | Self::Renamed {
                base_path: _,
                head_path,
            } => head_path,
            Self::Deleted { base_path } => base_path,
            Self::Modified { path } => path,
        }
    }
}
