use std::fmt;

use er::Er;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct RepositoryPath(String);

#[derive(Er)]
pub struct InvalidRepositoryPathError {
    pub repository_path: String,
    pub msg: &'static str,
}

impl RepositoryPath {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn segments(&self) -> impl Iterator<Item = &str> {
        self.0.split('/')
    }
}

impl TryFrom<String> for RepositoryPath {
    type Error = InvalidRepositoryPathError;

    fn try_from(repository_path: String) -> Result<Self, Self::Error> {
        let segments: Vec<&str> = repository_path.split('/').collect();
        let is_valid = segments.len() >= 2
            && segments
                .iter()
                .all(|segment| !segment.is_empty() && !segment.chars().any(char::is_whitespace));
        if is_valid {
            Ok(Self(repository_path))
        } else {
            Err(InvalidRepositoryPathError::new(
                repository_path,
                "expected a repository path like \"owner/name\"",
            ))
        }
    }
}

impl From<RepositoryPath> for String {
    fn from(RepositoryPath(repository_path): RepositoryPath) -> Self {
        repository_path
    }
}

impl fmt::Display for RepositoryPath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}
