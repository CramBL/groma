use serde::{Deserialize, Serialize};

use crate::{BodyMarker, LabelDefinition, LabelName, LineDelta, Severity};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvaluationPlan {
    pub desired_labels: Vec<LabelDefinition>,
    pub size: Option<SizeAssessment>,
    pub findings: Vec<Finding>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SizeAssessment {
    pub counted_lines: u32,
    /// The counted lines after `rules.size.multipliers`, which decide the label.
    pub weighted_lines: u32,
    pub label: LabelName,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Finding {
    MissingTests {
        severity: Severity,
        production_lines: LineDelta,
        min_prod_lines: u32,
        opt_out_labels: Vec<LabelName>,
        opt_out_body_markers: Vec<BodyMarker>,
    },
}
