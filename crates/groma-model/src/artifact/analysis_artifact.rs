use er::Er;
use serde::{Deserialize, Serialize};

use crate::{AnalysisReport, ReviewNumber};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalysisArtifact {
    pub schema_version: ArtifactSchemaVersion,
    pub review_number: Option<ReviewNumber>,
    pub report: AnalysisReport,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
pub enum ArtifactSchemaVersion {
    V1,
    /// Adds the `tooling` path category.
    V2,
    /// Counts documentation inside test code and blank lines separately, and gives areas a
    /// language.
    V3,
    /// Adds the `typescript` package language.
    V4,
    /// Adds the `c` and `cpp` package languages.
    V5,
}

#[derive(Er)]
pub struct UnsupportedArtifactSchemaVersionError {
    pub schema_version: u32,
    pub supported_schema_versions: &'static [u32],
}

impl TryFrom<u32> for ArtifactSchemaVersion {
    type Error = UnsupportedArtifactSchemaVersionError;

    fn try_from(schema_version: u32) -> Result<Self, Self::Error> {
        match schema_version {
            1 => Ok(Self::V1),
            2 => Ok(Self::V2),
            3 => Ok(Self::V3),
            4 => Ok(Self::V4),
            5 => Ok(Self::V5),
            _ => Err(UnsupportedArtifactSchemaVersionError::new(
                schema_version,
                &[1, 2, 3, 4, 5],
            )),
        }
    }
}

impl From<ArtifactSchemaVersion> for u32 {
    fn from(schema_version: ArtifactSchemaVersion) -> Self {
        match schema_version {
            ArtifactSchemaVersion::V1 => 1,
            ArtifactSchemaVersion::V2 => 2,
            ArtifactSchemaVersion::V3 => 3,
            ArtifactSchemaVersion::V4 => 4,
            ArtifactSchemaVersion::V5 => 5,
        }
    }
}
