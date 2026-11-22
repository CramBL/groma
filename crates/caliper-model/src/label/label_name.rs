use std::fmt;

use er::Er;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct LabelName(String);

#[derive(Er)]
pub struct InvalidLabelNameError {
    pub label_name: String,
    pub msg: &'static str,
}

impl LabelName {
    pub(crate) fn built_in(label_name: &'static str) -> Self {
        debug_assert!(
            Self::try_from(label_name.to_owned()).is_ok(),
            "built-in label name is valid"
        );
        Self(label_name.to_owned())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for LabelName {
    type Error = InvalidLabelNameError;

    fn try_from(label_name: String) -> Result<Self, Self::Error> {
        match label_text_problem(&label_name) {
            Some(msg) => Err(InvalidLabelNameError::new(label_name, msg)),
            None => Ok(Self(label_name)),
        }
    }
}

impl From<LabelName> for String {
    fn from(LabelName(label_name): LabelName) -> Self {
        label_name
    }
}

impl fmt::Display for LabelName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

pub(super) fn label_text_problem(text: &str) -> Option<&'static str> {
    if text.trim().is_empty() {
        Some("must not be blank")
    } else if text.trim_start() != text {
        Some("must not start with whitespace")
    } else if text.chars().any(char::is_control) {
        Some("must not contain control characters such as newlines or tabs")
    } else {
        None
    }
}
