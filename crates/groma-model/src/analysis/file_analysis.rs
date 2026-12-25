use serde::{Deserialize, Serialize};

use super::{ChangeLineCounts, LineCounts};
use crate::{FileChange, RevisionSide};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileAnalysis {
    pub change: FileChange,
    pub path_category: PathCategory,
    pub areas: Vec<Area>,
    pub excluded_from_size: bool,
    pub content: AnalyzedContent,
}

impl FileAnalysis {
    /// The file's counted lines, bucketed the way reports show them. `None` for a binary file.
    #[must_use]
    pub fn reported_line_counts(&self) -> Option<ChangeLineCounts> {
        match &self.content {
            AnalyzedContent::Binary => None,
            AnalyzedContent::Text {
                analyzer: _,
                line_counts,
                parse_notices: _,
            } => Some(ChangeLineCounts::from_path_category_and_line_counts(
                self.path_category,
                *line_counts,
            )),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PathCategory {
    Source,
    Test,
    Documentation,
    Ci,
    Example,
    Bench,
    Tooling,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Area {
    /// Artifacts before schema version 3 only know crates.
    #[serde(alias = "crate")]
    Package {
        #[serde(default = "PackageLanguage::default_in_artifacts_without_language")]
        language: PackageLanguage,
        #[serde(alias = "crate_name")]
        name: String,
    },
}

/// The language a package is written for, which decides how it is discovered and labeled.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackageLanguage {
    Rust,
    Python,
    #[serde(rename = "typescript")]
    TypeScript,
    C,
    Cpp,
}

impl PackageLanguage {
    pub const ALL: [Self; 5] = [
        Self::Rust,
        Self::Python,
        Self::TypeScript,
        Self::C,
        Self::Cpp,
    ];

    /// What the language calls a package.
    #[must_use]
    pub fn package_noun(self) -> &'static str {
        match self {
            Self::Rust => "crate",
            Self::Python | Self::TypeScript | Self::C | Self::Cpp => "package",
        }
    }

    fn default_in_artifacts_without_language() -> Self {
        Self::Rust
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AnalyzedContent {
    Binary,
    Text {
        analyzer: String,
        line_counts: LineCounts,
        parse_notices: Vec<ParseNotice>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParseNotice {
    pub side: RevisionSide,
    pub message: String,
}
