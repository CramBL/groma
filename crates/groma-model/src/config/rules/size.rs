use er::Er;
use serde::Deserialize;

use super::SizeMultipliers;
use crate::{HexColor, LabelDefinition, LabelName};

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SizeRule {
    pub enabled: bool,
    pub multipliers: SizeMultipliers,
    pub thresholds: SizeThresholds,
}

impl Default for SizeRule {
    fn default() -> Self {
        Self {
            enabled: true,
            multipliers: SizeMultipliers::default(),
            thresholds: SizeThresholds::default(),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(try_from = "Vec<SizeThresholdEntry>")]
pub struct SizeThresholds {
    bounded: Vec<BoundedSizeThreshold>,
    unbounded: LabelDefinition,
}

#[derive(Clone, Debug)]
pub struct BoundedSizeThreshold {
    pub label: LabelDefinition,
    pub max_lines: u32,
}

#[derive(Er)]
pub enum InvalidSizeThresholdsError {
    Empty,
    LastThresholdHasMaxLines {
        label: LabelName,
        max_lines: u32,
    },
    MaxLinesMissingBeforeLastThreshold {
        label: LabelName,
    },
    MaxLinesNotIncreasing {
        label: LabelName,
        max_lines: u32,
        previous_max_lines: u32,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SizeThresholdEntry {
    label: LabelName,
    max_lines: Option<u32>,
    color: Option<HexColor>,
    description: Option<String>,
}

impl SizeThresholds {
    #[must_use]
    pub fn bounded(&self) -> &[BoundedSizeThreshold] {
        &self.bounded
    }

    #[must_use]
    pub fn unbounded(&self) -> &LabelDefinition {
        &self.unbounded
    }

    pub fn labels(&self) -> impl Iterator<Item = &LabelDefinition> {
        self.bounded
            .iter()
            .map(
                |BoundedSizeThreshold {
                     label,
                     max_lines: _,
                 }| label,
            )
            .chain([&self.unbounded])
    }
}

impl TryFrom<Vec<SizeThresholdEntry>> for SizeThresholds {
    type Error = InvalidSizeThresholdsError;

    fn try_from(mut entries: Vec<SizeThresholdEntry>) -> Result<Self, Self::Error> {
        let Some(SizeThresholdEntry {
            label,
            max_lines,
            color,
            description,
        }) = entries.pop()
        else {
            return Err(InvalidSizeThresholdsError::empty());
        };
        if let Some(max_lines) = max_lines {
            return Err(InvalidSizeThresholdsError::last_threshold_has_max_lines(
                label, max_lines,
            ));
        }
        let unbounded = LabelDefinition {
            name: label,
            color,
            description,
        };

        let mut bounded = Vec::with_capacity(entries.len());
        for SizeThresholdEntry {
            label,
            max_lines,
            color,
            description,
        } in entries
        {
            let Some(max_lines) = max_lines else {
                return Err(
                    InvalidSizeThresholdsError::max_lines_missing_before_last_threshold(label),
                );
            };
            if let Some(BoundedSizeThreshold {
                max_lines: previous_max_lines,
                label: _,
            }) = bounded.last()
                && max_lines <= *previous_max_lines
            {
                return Err(InvalidSizeThresholdsError::MaxLinesNotIncreasing {
                    label,
                    max_lines,
                    previous_max_lines: *previous_max_lines,
                });
            }
            bounded.push(BoundedSizeThreshold {
                label: LabelDefinition {
                    name: label,
                    color,
                    description,
                },
                max_lines,
            });
        }
        Ok(Self { bounded, unbounded })
    }
}

impl Default for SizeThresholds {
    fn default() -> Self {
        let label = |name, color, description: &str| LabelDefinition {
            name: LabelName::built_in(name),
            color: Some(HexColor::built_in(color)),
            description: Some(description.to_owned()),
        };
        let bounded = |name, max_lines, color, description| BoundedSizeThreshold {
            label: label(name, color, description),
            max_lines,
        };
        Self {
            bounded: vec![
                bounded("size/XS", 25, "009900", "Up to 25 changed lines"),
                bounded("size/S", 100, "77bb00", "26-100 changed lines"),
                bounded("size/M", 300, "eebb00", "101-300 changed lines"),
                bounded("size/L", 600, "ee9900", "301-600 changed lines"),
                bounded("size/XL", 1200, "ee5500", "601-1200 changed lines"),
            ],
            unbounded: label("size/XXL", "ee0000", "Over 1200 changed lines"),
        }
    }
}
