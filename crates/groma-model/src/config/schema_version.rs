use er::Er;
use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "u32")]
pub enum SchemaVersion {
    V1,
}

#[derive(Er)]
pub struct UnsupportedSchemaVersionError {
    pub schema_version: u32,
    pub supported_schema_versions: &'static [u32],
}

impl TryFrom<u32> for SchemaVersion {
    type Error = UnsupportedSchemaVersionError;

    fn try_from(schema_version: u32) -> Result<Self, Self::Error> {
        match schema_version {
            1 => Ok(Self::V1),
            _ => Err(UnsupportedSchemaVersionError::new(schema_version, &[1])),
        }
    }
}
