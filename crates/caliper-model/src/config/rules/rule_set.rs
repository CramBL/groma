use serde::Deserialize;

use super::{CompositionRule, MissingTestsRule, SizeRule};

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RulesConfig {
    pub size: SizeRule,
    pub composition: CompositionRule,
    pub missing_tests: MissingTestsRule,
}
