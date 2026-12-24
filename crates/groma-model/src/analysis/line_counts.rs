use std::ops::Add;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineKind {
    Production,
    Test,
    Documentation,
    TestDocumentation,
    CommentOrBlank,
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
    pub comment_or_blank: LineDelta,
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
            comment_or_blank,
        } = self;
        let Self {
            production: other_production,
            test: other_test,
            documentation: other_documentation,
            test_documentation: other_test_documentation,
            comment_or_blank: other_comment_or_blank,
        } = other;
        Self {
            production: production + other_production,
            test: test + other_test,
            documentation: documentation + other_documentation,
            test_documentation: test_documentation + other_test_documentation,
            comment_or_blank: comment_or_blank + other_comment_or_blank,
        }
    }
}
