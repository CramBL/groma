use std::collections::BTreeMap;

use groma_model::{
    AnalysisReport, AnalyzedContent, ChangeLineCounts, Config, FileAnalysis, LabelName, LineDelta,
    PathCategory, TableColumnMapping, TableRowCounts,
};

use super::styles::{self, styled};

/// Layout for the `--explain` per-file attribution section in terminal reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExplainFormat {
    /// Area -> category tree with category subtotals and inline bucket deltas.
    Tree,
    /// Area -> aligned per-file table matching the summary comment columns.
    Table,
}

#[derive(Clone, Copy)]
struct FileEntry<'a> {
    file: &'a FileAnalysis,
    counts: ChangeLineCounts,
    analyzer: &'a str,
    is_binary: bool,
}

impl<'a> FileEntry<'a> {
    fn from_file(file: &'a FileAnalysis) -> Self {
        match &file.content {
            AnalyzedContent::Binary => Self {
                file,
                counts: ChangeLineCounts::default(),
                analyzer: "binary",
                is_binary: true,
            },
            AnalyzedContent::Text {
                analyzer,
                line_counts,
                parse_notices: _,
            } => Self {
                file,
                counts: ChangeLineCounts::from_path_category_and_line_counts(
                    file.path_category,
                    *line_counts,
                ),
                analyzer: analyzer.as_str(),
                is_binary: false,
            },
        }
    }

    fn counted_lines(&self, count_blank_lines: bool) -> u32 {
        if self.file.excluded_from_size {
            0
        } else {
            self.counts.changed_lines(count_blank_lines)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum AreaGroupKey {
    Label(String),
    Unattributed,
}

impl AreaGroupKey {
    fn display_name(&self) -> &str {
        match self {
            Self::Label(name) => name.as_str(),
            Self::Unattributed => "(unattributed)",
        }
    }
}

struct AreaGroup<'a> {
    key: AreaGroupKey,
    total: ChangeLineCounts,
    files: Vec<FileEntry<'a>>,
}

pub(super) fn render_attribution(
    report: &AnalysisReport,
    config: &Config,
    format: ExplainFormat,
    area_filter: &[LabelName],
) -> Vec<String> {
    let count_blank_lines = config.publish.count_blank_lines;
    let columns = config.publish.columns;
    let groups = build_area_groups(report, config, area_filter, count_blank_lines);
    let mut lines = vec![styled(styles::HEADING, "[Attribution]")];
    if groups.is_empty() {
        lines.push(if area_filter.is_empty() {
            "  (none)".to_owned()
        } else {
            "  (no matching areas)".to_owned()
        });
        return lines;
    }

    for (index, group) in groups.iter().enumerate() {
        if index > 0 {
            lines.push(String::new());
        }
        match format {
            ExplainFormat::Tree => {
                render_tree_group(&mut lines, group, columns, count_blank_lines);
            }
            ExplainFormat::Table => {
                render_table_group(&mut lines, group, columns, count_blank_lines);
            }
        }
    }
    lines
}

fn build_area_groups<'a>(
    report: &'a AnalysisReport,
    config: &Config,
    area_filter: &[LabelName],
    count_blank_lines: bool,
) -> Vec<AreaGroup<'a>> {
    let mut by_key: BTreeMap<AreaGroupKey, Vec<FileEntry<'a>>> = BTreeMap::new();
    for file in &report.files {
        let entry = FileEntry::from_file(file);
        let mut labels: Vec<String> = file
            .areas
            .iter()
            .flat_map(|area| config.area_labels(area))
            .map(|area_label| area_label.name())
            .collect();
        labels.sort();
        labels.dedup();
        if labels.is_empty() {
            if area_filter.is_empty() {
                by_key
                    .entry(AreaGroupKey::Unattributed)
                    .or_default()
                    .push(entry);
            }
        } else {
            for label in labels {
                if !area_filter.is_empty()
                    && !area_filter.iter().any(|filter| filter.as_str() == label)
                {
                    continue;
                }
                by_key
                    .entry(AreaGroupKey::Label(label))
                    .or_default()
                    .push(entry);
            }
        }
    }

    let mut groups: Vec<AreaGroup<'a>> = by_key
        .into_iter()
        .map(|(key, files)| {
            let total = files
                .iter()
                .filter(|entry| !entry.file.excluded_from_size)
                .fold(ChangeLineCounts::default(), |sum, entry| sum + entry.counts);
            AreaGroup { key, total, files }
        })
        .collect();

    groups.sort_by(|left, right| {
        matches!(left.key, AreaGroupKey::Unattributed)
            .cmp(&matches!(right.key, AreaGroupKey::Unattributed))
            .then_with(|| {
                right
                    .total
                    .changed_lines(count_blank_lines)
                    .cmp(&left.total.changed_lines(count_blank_lines))
            })
            .then_with(|| left.key.cmp(&right.key))
    });
    groups
}

const CATEGORY_ORDER: [PathCategory; 7] = [
    PathCategory::Source,
    PathCategory::Bench,
    PathCategory::Example,
    PathCategory::Tooling,
    PathCategory::Ci,
    PathCategory::Documentation,
    PathCategory::Test,
];

fn render_tree_group(
    lines: &mut Vec<String>,
    group: &AreaGroup<'_>,
    columns: TableColumnMapping,
    count_blank_lines: bool,
) {
    let summary = format_area_summary(group.total, columns, count_blank_lines);
    let file_count = format_file_count(group.files.len());
    lines.push(format!(
        "{}  {summary}  ({file_count})",
        styled(styles::HEADING, group.key.display_name())
    ));

    for category in CATEGORY_ORDER {
        let mut entries: Vec<FileEntry<'_>> = group
            .files
            .iter()
            .copied()
            .filter(|entry| entry.file.path_category == category)
            .collect();
        if entries.is_empty() {
            continue;
        }
        entries.sort_by(|left, right| {
            right
                .counted_lines(count_blank_lines)
                .cmp(&left.counted_lines(count_blank_lines))
                .then_with(|| {
                    left.file
                        .change
                        .current_path()
                        .cmp(right.file.change.current_path())
                })
        });

        let category_total = entries
            .iter()
            .filter(|entry| !entry.file.excluded_from_size)
            .fold(ChangeLineCounts::default(), |sum, entry| sum + entry.counts);
        let category_label = category_heading(category, columns);
        let category_summary = format_detailed_buckets(category_total, count_blank_lines);
        let blank_suffix = if !count_blank_lines && category_total.blank != LineDelta::default() {
            format!("  (blank {})", signed(category_total.blank))
        } else {
            String::new()
        };
        lines.push(format!(
            "  {category_label} ({})  {category_summary}{blank_suffix}",
            format_file_count(entries.len())
        ));

        let path_width = entries
            .iter()
            .map(|entry| entry.file.change.current_path().as_str().len())
            .max()
            .unwrap_or(0);
        let rendered_buckets: Vec<String> = entries
            .iter()
            .map(|entry| format_file_buckets(*entry, count_blank_lines))
            .collect();
        let bucket_width = rendered_buckets.iter().map(String::len).max().unwrap_or(0);

        for (entry, buckets) in entries.iter().zip(rendered_buckets.iter()) {
            let path = entry.file.change.current_path().as_str();
            let note = if entry.file.excluded_from_size {
                format!("[{}, excluded from size]", entry.analyzer)
            } else {
                format!("[{}]", entry.analyzer)
            };
            lines.push(format!(
                "    {path:<path_width$}  {buckets:<bucket_width$}  {}",
                styled(styles::KEEP, &note)
            ));
        }
    }
}

fn render_table_group(
    lines: &mut Vec<String>,
    group: &AreaGroup<'_>,
    columns: TableColumnMapping,
    count_blank_lines: bool,
) {
    lines.push(format!(
        "{}  ({})",
        styled(styles::HEADING, group.key.display_name()),
        format_file_count(group.files.len())
    ));

    let mut entries = group.files.clone();
    entries.sort_by(|left, right| {
        right
            .counted_lines(count_blank_lines)
            .cmp(&left.counted_lines(count_blank_lines))
            .then_with(|| {
                left.file
                    .change
                    .current_path()
                    .cmp(right.file.change.current_path())
            })
    });

    let rows: Vec<[String; 8]> = entries
        .iter()
        .map(|entry| {
            let analyzer = if entry.file.excluded_from_size {
                format!("{} (excluded)", entry.analyzer)
            } else {
                entry.analyzer.to_owned()
            };
            let TableRowCounts {
                production,
                tests,
                docs,
                comments,
                other,
            } = entry.counts.table_row(columns, count_blank_lines);
            [
                entry.file.change.current_path().as_str().to_owned(),
                category_short_name(entry.file.path_category).to_owned(),
                compact_delta(production),
                compact_delta(tests),
                compact_delta(docs),
                compact_delta(comments),
                compact_delta(other),
                analyzer,
            ]
        })
        .collect();

    let headers = [
        "File", "Category", "Prod", "Tests", "Docs", "Comments", "Other", "Analyzer",
    ];
    let mut widths = headers.map(str::len);
    for row in &rows {
        for (width, cell) in widths.iter_mut().zip(row.iter()) {
            *width = (*width).max(cell.len());
        }
    }

    lines.push(format_table_row(&headers.map(str::to_owned), &widths));
    for row in &rows {
        lines.push(format_table_row(row, &widths));
    }
}

fn format_table_row(cells: &[String; 8], widths: &[usize; 8]) -> String {
    format!(
        "  {:<w0$}  {:<w1$}  {:>w2$}  {:>w3$}  {:>w4$}  {:>w5$}  {:>w6$}  {}",
        cells[0],
        cells[1],
        cells[2],
        cells[3],
        cells[4],
        cells[5],
        cells[6],
        cells[7],
        w0 = widths[0],
        w1 = widths[1],
        w2 = widths[2],
        w3 = widths[3],
        w4 = widths[4],
        w5 = widths[5],
        w6 = widths[6],
    )
}

fn category_heading(category: PathCategory, columns: TableColumnMapping) -> String {
    match category {
        PathCategory::Source => "source".to_owned(),
        PathCategory::Test => "test".to_owned(),
        PathCategory::Documentation => "docs".to_owned(),
        PathCategory::Ci => "ci -> other".to_owned(),
        PathCategory::Tooling => "tooling -> other".to_owned(),
        PathCategory::Example => format!("example -> {}", columns.examples.short_name()),
        PathCategory::Bench => format!("bench -> {}", columns.benches.short_name()),
    }
}

fn category_short_name(category: PathCategory) -> &'static str {
    match category {
        PathCategory::Source => "source",
        PathCategory::Test => "test",
        PathCategory::Documentation => "docs",
        PathCategory::Ci => "ci",
        PathCategory::Tooling => "tooling",
        PathCategory::Example => "example",
        PathCategory::Bench => "bench",
    }
}

fn format_area_summary(
    counts: ChangeLineCounts,
    columns: TableColumnMapping,
    count_blank_lines: bool,
) -> String {
    let TableRowCounts {
        production,
        tests,
        docs,
        comments,
        other,
    } = counts.table_row(columns, count_blank_lines);
    let parts: Vec<String> = [
        ("prod", production),
        ("tests", tests),
        ("docs", docs),
        ("comments", comments),
        ("other", other),
    ]
    .into_iter()
    .filter(|(_, delta)| *delta != LineDelta::default())
    .map(|(name, delta)| format!("{name} {}", signed(delta)))
    .collect();
    if parts.is_empty() {
        "0".to_owned()
    } else {
        parts.join(" | ")
    }
}

fn format_detailed_buckets(counts: ChangeLineCounts, count_blank_lines: bool) -> String {
    let mut parts: Vec<String> = [
        ("prod", counts.production),
        ("tests", counts.test),
        ("docs", counts.documentation),
        ("ci", counts.ci),
        ("tooling", counts.tooling),
        ("examples", counts.examples),
        ("benches", counts.benches),
        ("comments", counts.comment),
    ]
    .into_iter()
    .filter(|(_, delta)| *delta != LineDelta::default())
    .map(|(name, delta)| format!("{name} {}", signed(delta)))
    .collect();
    if count_blank_lines && counts.blank != LineDelta::default() {
        parts.push(format!("blank {}", signed(counts.blank)));
    }
    if parts.is_empty() {
        "0".to_owned()
    } else {
        parts.join(", ")
    }
}

fn format_file_buckets(entry: FileEntry<'_>, count_blank_lines: bool) -> String {
    if entry.is_binary {
        return "binary".to_owned();
    }
    let detailed = format_detailed_buckets(entry.counts, count_blank_lines);
    if detailed == "0" && entry.counts.blank != LineDelta::default() {
        format!("blank {} (not counted)", signed(entry.counts.blank))
    } else {
        detailed
    }
}

fn format_file_count(count: usize) -> String {
    if count == 1 {
        "1 file".to_owned()
    } else {
        format!("{count} files")
    }
}

fn signed(LineDelta { added, deleted }: LineDelta) -> String {
    format!("+{added} / -{deleted}")
}

fn compact_delta(LineDelta { added, deleted }: LineDelta) -> String {
    if added == 0 && deleted == 0 {
        "0".to_owned()
    } else {
        format!("+{added}/-{deleted}")
    }
}
