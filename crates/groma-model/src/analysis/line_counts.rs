use std::ops::Add;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineKind {
    Production,
    Test,
    Documentation,
    TestDocumentation,
    Comment,
    Blank,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineDelta {
    pub added: u32,
    pub deleted: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineCounts {
    pub production: LineDelta,
    pub test: LineDelta,
    pub documentation: LineDelta,
    /// Documentation inside test code, which reports show together with other documentation.
    #[serde(default)]
    pub test_documentation: LineDelta,
    /// Artifacts before schema version 3 count blank lines here too.
    #[serde(alias = "comment_or_blank")]
    pub comment: LineDelta,
    #[serde(default)]
    pub blank: LineDelta,
}

impl LineDelta {
    #[must_use]
    pub fn changed_lines(self) -> u32 {
        let Self { added, deleted } = self;
        added.saturating_add(deleted)
    }
}

impl Add for LineDelta {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        let Self { added, deleted } = self;
        let Self {
            added: other_added,
            deleted: other_deleted,
        } = other;
        Self {
            added: added.saturating_add(other_added),
            deleted: deleted.saturating_add(other_deleted),
        }
    }
}

impl Add for LineCounts {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        let Self {
            production,
            test,
            documentation,
            test_documentation,
            comment,
            blank,
        } = self;
        let Self {
            production: other_production,
            test: other_test,
            documentation: other_documentation,
            test_documentation: other_test_documentation,
            comment: other_comment,
            blank: other_blank,
        } = other;
        Self {
            production: production + other_production,
            test: test + other_test,
            documentation: documentation + other_documentation,
            test_documentation: test_documentation + other_test_documentation,
            comment: comment + other_comment,
            blank: blank + other_blank,
        }
    }
}
