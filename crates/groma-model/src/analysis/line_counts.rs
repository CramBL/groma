use std::ops::Add;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineKind {
    Production,
    Test,
    Documentation,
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
    pub comment_or_blank: LineDelta,
}

impl LineCounts {
    /// Added plus deleted lines across every kind.
    #[must_use]
    pub fn changed_lines(self) -> u32 {
        let Self {
            production,
            test,
            documentation,
            comment_or_blank,
        } = self;
        [production, test, documentation, comment_or_blank]
            .into_iter()
            .map(|LineDelta { added, deleted }| added.saturating_add(deleted))
            .fold(0, u32::saturating_add)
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
            comment_or_blank,
        } = self;
        let Self {
            production: other_production,
            test: other_test,
            documentation: other_documentation,
            comment_or_blank: other_comment_or_blank,
        } = other;
        Self {
            production: production + other_production,
            test: test + other_test,
            documentation: documentation + other_documentation,
            comment_or_blank: comment_or_blank + other_comment_or_blank,
        }
    }
}
