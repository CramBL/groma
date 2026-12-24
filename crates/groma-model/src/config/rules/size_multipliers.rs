use std::fmt;

use er::Er;
use serde::Deserialize;

use crate::LineDelta;

/// How much a changed line of each kind weighs toward the size label.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SizeMultipliers {
    pub production: SizeMultiplier,
    pub tests: SizeMultiplier,
    pub docs: SizeMultiplier,
    pub comments: SizeMultiplier,
    pub ci: SizeMultiplier,
    pub tooling: SizeMultiplier,
    pub examples: SizeMultiplier,
    pub benches: SizeMultiplier,
    /// Only applies when `publish.count_blank_lines` is set.
    pub blank_lines: SizeMultiplier,
}

impl SizeMultipliers {
    /// The multipliers that change the size, under their config names.
    #[must_use]
    pub fn customized(self, count_blank_lines: bool) -> Vec<(&'static str, SizeMultiplier)> {
        let Self {
            production,
            tests,
            docs,
            comments,
            ci,
            tooling,
            examples,
            benches,
            blank_lines,
        } = self;
        [
            ("production", production),
            ("tests", tests),
            ("docs", docs),
            ("comments", comments),
            ("ci", ci),
            ("tooling", tooling),
            ("examples", examples),
            ("benches", benches),
        ]
        .into_iter()
        .chain(count_blank_lines.then_some(("blank_lines", blank_lines)))
        .filter(|(_, multiplier)| *multiplier != SizeMultiplier::default())
        .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(try_from = "f64")]
pub struct SizeMultiplier(f64);

#[derive(Er)]
pub struct InvalidSizeMultiplierError {
    pub multiplier: f64,
    pub msg: &'static str,
}

impl SizeMultiplier {
    #[must_use]
    pub fn weigh(self, line_delta: LineDelta) -> f64 {
        f64::from(line_delta.changed_lines()) * self.0
    }
}

impl fmt::Display for SizeMultiplier {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}x", self.0)
    }
}

impl Default for SizeMultiplier {
    fn default() -> Self {
        Self(1.0)
    }
}

impl TryFrom<f64> for SizeMultiplier {
    type Error = InvalidSizeMultiplierError;

    fn try_from(multiplier: f64) -> Result<Self, Self::Error> {
        if multiplier.is_finite() && multiplier >= 0.0 {
            Ok(Self(multiplier))
        } else {
            Err(InvalidSizeMultiplierError::new(
                multiplier,
                "expected zero or a positive number, for example 0.3",
            ))
        }
    }
}
