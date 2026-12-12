use std::ops::Add;

use super::{LineCounts, LineDelta, PathCategory};

/// Line counts grouped the way reports show them.
///
/// The production lines of a CI file are not production code, so they are reported under `ci`
/// instead. They still count as changed lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChangeLineCounts {
    pub production: LineDelta,
    pub test: LineDelta,
    pub documentation: LineDelta,
    pub ci: LineDelta,
    pub comment_or_blank: LineDelta,
}

impl ChangeLineCounts {
    /// Buckets the counted lines of a file by its path category.
    #[must_use]
    pub fn of_file(path_category: PathCategory, line_counts: LineCounts) -> Self {
        let LineCounts {
            production,
            test,
            documentation,
            comment_or_blank,
        } = line_counts;
        let (production, ci) = match path_category {
            PathCategory::Ci => (LineDelta::default(), production),
            PathCategory::Source
            | PathCategory::Test
            | PathCategory::Documentation
            | PathCategory::Example
            | PathCategory::Bench => (production, LineDelta::default()),
        };
        Self {
            production,
            test,
            documentation,
            ci,
            comment_or_blank,
        }
    }

    /// Added plus deleted lines across every bucket.
    #[must_use]
    pub fn changed_lines(self) -> u32 {
        let Self {
            production,
            test,
            documentation,
            ci,
            comment_or_blank,
        } = self;
        [production, test, documentation, ci, comment_or_blank]
            .into_iter()
            .map(|LineDelta { added, deleted }| added.saturating_add(deleted))
            .fold(0, u32::saturating_add)
    }

    /// Everything that is neither production, test nor documentation: comments, blank lines and CI.
    #[must_use]
    pub fn other(self) -> LineDelta {
        self.comment_or_blank + self.ci
    }
}

impl Add for ChangeLineCounts {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        let Self {
            production,
            test,
            documentation,
            ci,
            comment_or_blank,
        } = self;
        let Self {
            production: other_production,
            test: other_test,
            documentation: other_documentation,
            ci: other_ci,
            comment_or_blank: other_comment_or_blank,
        } = other;
        Self {
            production: production + other_production,
            test: test + other_test,
            documentation: documentation + other_documentation,
            ci: ci + other_ci,
            comment_or_blank: comment_or_blank + other_comment_or_blank,
        }
    }
}
