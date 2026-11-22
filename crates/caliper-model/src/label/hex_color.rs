use er::Er;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct HexColor(String);

#[derive(Er)]
pub struct InvalidHexColorError {
    pub color: String,
    pub msg: &'static str,
}

impl HexColor {
    pub(crate) fn built_in(color: &'static str) -> Self {
        debug_assert!(
            Self::try_from(color.to_owned()).is_ok(),
            "built-in color is valid"
        );
        Self(color.to_owned())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for HexColor {
    type Error = InvalidHexColorError;

    fn try_from(color: String) -> Result<Self, Self::Error> {
        if color.starts_with('#') {
            Err(InvalidHexColorError::new(
                color,
                "omit the leading '#', for example \"1d76db\"",
            ))
        } else if color.len() != 6 || !color.chars().all(|character| character.is_ascii_hexdigit())
        {
            Err(InvalidHexColorError::new(
                color,
                "expected exactly 6 hex digits, for example \"1d76db\"",
            ))
        } else {
            Ok(Self(color.to_ascii_lowercase()))
        }
    }
}

impl From<HexColor> for String {
    fn from(HexColor(color): HexColor) -> Self {
        color
    }
}
