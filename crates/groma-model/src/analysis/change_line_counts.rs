use std::ops::Add;

use super::{LineCounts, LineDelta, PathCategory};

/// Line counts grouped the way reports show them.
///
/// The production lines of CI, tooling, example and bench files are not production code, so they
/// are reported in their own buckets instead. They still count as changed lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChangeLineCounts {
    pub production: LineDelta,
    pub test: LineDelta,
    pub documentation: LineDelta,
    pub ci: LineDelta,
    pub tooling: LineDelta,
    pub examples: LineDelta,
    pub benches: LineDelta,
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
            test_documentation,
            comment_or_blank,
        } = line_counts;
        let mut counts = Self {
            test,
            documentation: documentation + test_documentation,
            comment_or_blank,
            ..Self::default()
        };
        let production_bucket = match path_category {
            PathCategory::Ci => &mut counts.ci,
            PathCategory::Tooling => &mut counts.tooling,
            PathCategory::Example => &mut counts.examples,
            PathCategory::Bench => &mut counts.benches,
            PathCategory::Source | PathCategory::Test | PathCategory::Documentation => {
                &mut counts.production
            }
        };
        *production_bucket = production;
        counts
    }

    fn buckets(self) -> [LineDelta; 8] {
        let Self {
            production,
            test,
            documentation,
            ci,
            tooling,
            examples,
            benches,
            comment_or_blank,
        } = self;
        [
            production,
            test,
            documentation,
            ci,
            tooling,
            examples,
            benches,
            comment_or_blank,
        ]
    }

    /// Added plus deleted lines across every bucket.
    #[must_use]
    pub fn changed_lines(self) -> u32 {
        self.buckets()
            .into_iter()
            .map(|LineDelta { added, deleted }| added.saturating_add(deleted))
            .fold(0, u32::saturating_add)
    }

    /// Everything that is neither production, test nor documentation: comments, blank lines, CI,
    /// tooling, examples and benches.
    #[must_use]
    pub fn other(self) -> LineDelta {
        let Self {
            production: _,
            test: _,
            documentation: _,
            ci,
            tooling,
            examples,
            benches,
            comment_or_blank,
        } = self;
        comment_or_blank + ci + tooling + examples + benches
    }
}

impl Add for ChangeLineCounts {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        let mut sums = self.buckets();
        for (sum, other) in sums.iter_mut().zip(other.buckets()) {
            *sum = *sum + other;
        }
        let [
            production,
            test,
            documentation,
            ci,
            tooling,
            examples,
            benches,
            comment_or_blank,
        ] = sums;
        Self {
            production,
            test,
            documentation,
            ci,
            tooling,
            examples,
            benches,
            comment_or_blank,
        }
    }
}
