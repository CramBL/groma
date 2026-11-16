use er::Er;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct RevisionId(String);

#[derive(Er)]
pub struct InvalidRevisionIdError {
    pub revision_id: String,
    pub msg: &'static str,
}

impl RevisionId {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for RevisionId {
    type Error = InvalidRevisionIdError;

    fn try_from(revision_id: String) -> Result<Self, Self::Error> {
        let is_full_object_id = matches!(revision_id.len(), 40 | 64)
            && revision_id
                .chars()
                .all(|character| matches!(character, '0'..='9' | 'a'..='f'));
        if is_full_object_id {
            Ok(Self(revision_id))
        } else {
            Err(InvalidRevisionIdError::new(
                revision_id,
                "expected a full lowercase SHA-1 or SHA-256 object id",
            ))
        }
    }
}

impl From<RevisionId> for String {
    fn from(RevisionId(revision_id): RevisionId) -> Self {
        revision_id
    }
}
