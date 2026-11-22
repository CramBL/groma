use er::Er;
use serde::Deserialize;

use super::label_name::label_text_problem;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct LabelPrefix(String);

#[derive(Er)]
pub struct InvalidLabelPrefixError {
    pub label_prefix: String,
    pub msg: &'static str,
}

impl LabelPrefix {
    pub(crate) fn built_in(label_prefix: &'static str) -> Self {
        debug_assert!(
            Self::try_from(label_prefix.to_owned()).is_ok(),
            "built-in label prefix is valid"
        );
        Self(label_prefix.to_owned())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for LabelPrefix {
    type Error = InvalidLabelPrefixError;

    fn try_from(label_prefix: String) -> Result<Self, Self::Error> {
        match label_text_problem(&label_prefix) {
            Some(msg) => Err(InvalidLabelPrefixError::new(label_prefix, msg)),
            None => Ok(Self(label_prefix)),
        }
    }
}
