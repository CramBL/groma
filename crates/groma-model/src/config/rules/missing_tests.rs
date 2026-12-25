use er::Er;
use serde::{Deserialize, Serialize};

use crate::LabelName;

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MissingTestsRule {
    pub enabled: bool,
    pub min_prod_lines: u32,
    pub label: LabelName,
    pub opt_out_labels: Vec<LabelName>,
    pub opt_out_body_markers: Vec<BodyMarker>,
    pub severity: Severity,
    /// Categories whose changed lines satisfy the missing-tests check.
    pub satisfied_by: Vec<MissingTestsSatisfier>,
}

impl Default for MissingTestsRule {
    fn default() -> Self {
        Self {
            enabled: true,
            min_prod_lines: 15,
            label: LabelName::built_in("needs-tests"),
            opt_out_labels: vec![LabelName::built_in("no-tests-needed")],
            opt_out_body_markers: vec![BodyMarker::built_in("[skip-tests]")],
            severity: Severity::Warning,
            satisfied_by: vec![MissingTestsSatisfier::Tests],
        }
    }
}

/// Categories that can satisfy the missing-tests rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MissingTestsSatisfier {
    #[serde(alias = "test")]
    Tests,
    #[serde(alias = "example")]
    Examples,
    #[serde(alias = "bench")]
    Benches,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Severity {
    #[serde(rename = "warn")]
    Warning,
    #[serde(rename = "info")]
    Info,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct BodyMarker(String);

#[derive(Er)]
pub struct InvalidBodyMarkerError {
    pub body_marker: String,
    pub msg: &'static str,
}

impl BodyMarker {
    fn built_in(body_marker: &'static str) -> Self {
        debug_assert!(
            Self::try_from(body_marker.to_owned()).is_ok(),
            "built-in body marker is valid"
        );
        Self(body_marker.to_owned())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for BodyMarker {
    type Error = InvalidBodyMarkerError;

    fn try_from(body_marker: String) -> Result<Self, Self::Error> {
        if body_marker.trim().is_empty() {
            Err(InvalidBodyMarkerError::new(
                body_marker,
                "must not be blank",
            ))
        } else {
            Ok(Self(body_marker))
        }
    }
}

impl From<BodyMarker> for String {
    fn from(BodyMarker(body_marker): BodyMarker) -> Self {
        body_marker
    }
}
