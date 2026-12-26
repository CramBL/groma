use std::ops::Add;

use super::{LineCounts, LineDelta, PathCategory};
use crate::{TableColumn, TableColumnMapping};

/// Line counts rolled up into the five summary table columns.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TableRowCounts {
    pub production: LineDelta,
    pub tests: LineDelta,
    pub docs: LineDelta,
    pub comments: LineDelta,
    pub other: LineDelta,
}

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
    pub comment: LineDelta,
    pub blank: LineDelta,
}

impl ChangeLineCounts {
    /// Buckets the counted lines of a file by its path category.
    #[must_use]
    pub fn from_path_category_and_line_counts(
        path_category: PathCategory,
        line_counts: LineCounts,
    ) -> Self {
        let LineCounts {
            production,
            test,
            documentation,
            test_documentation,
            comment,
            blank,
        } = line_counts;
        let mut counts = Self {
            test,
            documentation: documentation + test_documentation,
            comment,
            blank,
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

    fn buckets(self) -> [LineDelta; 9] {
        let Self {
            production,
            test,
            documentation,
            ci,
            tooling,
            examples,
            benches,
            comment,
            blank,
        } = self;
        [
            production,
            test,
            documentation,
            ci,
            tooling,
            examples,
            benches,
            comment,
            blank,
        ]
    }

    /// Added plus deleted lines across every bucket, with blank lines only when they count.
    #[must_use]
    pub fn changed_lines(self, count_blank_lines: bool) -> u32 {
        (self.production + self.test + self.documentation + self.other(count_blank_lines))
            .changed_lines()
    }

    /// Everything that is neither production, test nor documentation: comments, CI, tooling,
    /// examples and benches, and blank lines when they count.
    #[must_use]
    pub fn other(self, count_blank_lines: bool) -> LineDelta {
        let Self {
            production: _,
            test: _,
            documentation: _,
            ci,
            tooling,
            examples,
            benches,
            comment,
            blank,
        } = self;
        let other = comment + ci + tooling + examples + benches;
        if count_blank_lines {
            other + blank
        } else {
            other
        }
    }

    /// Rolls the buckets into the five summary table columns according to `columns`.
    #[must_use]
    pub fn table_row(self, columns: TableColumnMapping, count_blank_lines: bool) -> TableRowCounts {
        let mut row = TableRowCounts {
            production: self.production,
            tests: self.test,
            docs: self.documentation,
            comments: self.comment,
            other: if count_blank_lines {
                self.ci + self.tooling + self.blank
            } else {
                self.ci + self.tooling
            },
        };
        for (column, delta) in [
            (columns.examples, self.examples),
            (columns.benches, self.benches),
        ] {
            let target = match column {
                TableColumn::Other => &mut row.other,
                TableColumn::Production => &mut row.production,
                TableColumn::Tests => &mut row.tests,
                TableColumn::Docs => &mut row.docs,
                TableColumn::Comments => &mut row.comments,
            };
            *target = *target + delta;
        }
        row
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
            comment,
            blank,
        ] = sums;
        Self {
            production,
            test,
            documentation,
            ci,
            tooling,
            examples,
            benches,
            comment,
            blank,
        }
    }
}
