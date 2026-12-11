use er::Er;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RustConfig {
    pub test_attributes: Vec<AttributePath>,
}

impl Default for RustConfig {
    fn default() -> Self {
        Self {
            test_attributes: [
                "proptest",
                "rstest",
                "tokio::test",
                "test_case",
                "wasm_bindgen_test",
                "serial_test::serial",
                "test_log::test",
            ]
            .into_iter()
            .map(AttributePath::built_in)
            .collect(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct AttributePath(String);

#[derive(Er)]
pub struct InvalidAttributePathError {
    pub attribute_path: String,
    pub msg: &'static str,
}

impl AttributePath {
    fn built_in(attribute_path: &'static str) -> Self {
        debug_assert!(
            Self::try_from(attribute_path.to_owned()).is_ok(),
            "built-in attribute path is valid"
        );
        Self(attribute_path.to_owned())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn segments(&self) -> impl Iterator<Item = &str> {
        self.0.split("::")
    }
}

impl TryFrom<String> for AttributePath {
    type Error = InvalidAttributePathError;

    fn try_from(attribute_path: String) -> Result<Self, Self::Error> {
        let is_identifier = |segment: &str| {
            let mut characters = segment.chars();
            characters
                .next()
                .is_some_and(|first| first == '_' || first.is_alphabetic())
                && characters.all(|character| character == '_' || character.is_alphanumeric())
        };
        if attribute_path.split("::").all(is_identifier) {
            Ok(Self(attribute_path))
        } else {
            Err(InvalidAttributePathError::new(
                attribute_path,
                "expected an attribute path without '#[...]', for example \"tokio::test\"",
            ))
        }
    }
}
