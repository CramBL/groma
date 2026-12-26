use std::collections::BTreeMap;
use std::num::NonZeroUsize;

use groma_model::{
    AnalysisReport, AnalyzedContent, AreaLabel, BodyMarker, CalloutSyntax, ChangeLineCounts,
    Config, EvaluationPlan, FileAnalysis, Finding, LabelName, LineDelta, PackageLanguage,
    ParseNotice, RenderCapabilities, RevisionSide, RulesConfig, Severity, SizeAssessment,
    SizeMultiplier, TableColumn, TableColumnMapping, TableRowCounts,
};

use super::formatting::{code_span, either_or, line_delta};

const LOGO_URL: &str =
    "https://raw.githubusercontent.com/CramBL/groma/trunk/artwork/groma-icon.svg";
const LOGO_LINK: &str = "https://github.com/CramBL/groma";
const LOGO_ALT: &str = "groma";
const LOGO_HEIGHT_PIXELS: u32 = 40;

/// The project icon, linked, so a reader who likes the comment can find it.
pub(super) fn logo() -> String {
    format!(
        r#"<a href="{LOGO_LINK}"><img src="{LOGO_URL}" alt="{LOGO_ALT}" height="{LOGO_HEIGHT_PIXELS}"></a>"#
    )
}

pub(super) fn finding(
    finding: &Finding,
    RenderCapabilities {
        callouts,
        collapsible_sections: _,
    }: RenderCapabilities,
) -> String {
    match finding {
        Finding::MissingTests {
            severity,
            production_lines,
            min_prod_lines: _,
            opt_out_labels,
            opt_out_body_markers,
        } => {
            let headline = format!(
                "**Missing tests:** {} production lines changed with no test changes detected.",
                code_span(&line_delta(*production_lines))
            );
            let advice = missing_tests_advice(opt_out_labels, opt_out_body_markers);
            callout(callouts, *severity, &[headline, advice])
        }
    }
}

fn missing_tests_advice(
    opt_out_labels: &[LabelName],
    opt_out_body_markers: &[BodyMarker],
) -> String {
    let labels: Vec<String> = opt_out_labels
        .iter()
        .map(|label| code_span(label.as_str()))
        .collect();
    let markers: Vec<String> = opt_out_body_markers
        .iter()
        .map(|marker| code_span(marker.as_str()))
        .collect();
    let mut options = vec!["add tests".to_owned()];
    if let Some(labels) = either_or(&labels) {
        options.push(format!("apply the {labels} label"));
    }
    if let Some(markers) = either_or(&markers) {
        options.push(format!("include {markers} in the PR description"));
    }
    let sentence = match options.as_slice() {
        [first @ .., last] if !first.is_empty() => format!("{}, or {last}", first.join(", ")),
        _ => options.join(""),
    };
    let mut characters = sentence.chars();
    characters.next().map_or_else(String::new, |first| {
        format!("{}{}.", first.to_uppercase(), characters.as_str())
    })
}

fn callout(callouts: CalloutSyntax, severity: Severity, lines: &[String]) -> String {
    let (alert, title) = match severity {
        Severity::Warning => ("WARNING", "Warning"),
        Severity::Info => ("NOTE", "Note"),
    };
    let quoted = |line: &String| format!("> {line}");
    match callouts {
        CalloutSyntax::Alerts => std::iter::once(format!("> [!{alert}]"))
            .chain(lines.iter().map(quoted))
            .collect::<Vec<_>>()
            .join("\n"),
        CalloutSyntax::Blockquote => lines
            .iter()
            .enumerate()
            .map(|(index, line)| {
                if index == 0 {
                    format!("> **{title}:** {line}")
                } else {
                    quoted(line)
                }
            })
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

/// What a row of the change table stands for: a group, aggregating every file its members own,
/// a package, aggregating every file it owns, or a single file that no package owns.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum RowName {
    Group {
        label: String,
    },
    Package {
        label: String,
        language: PackageLanguage,
    },
    File(String),
}

impl RowName {
    fn rendered(&self) -> String {
        match self {
            Self::Group { label } | Self::Package { label, language: _ } => code_span(label),
            Self::File(path) => code_span(path),
        }
    }
}

/// The changed lines per group, per package and per unattributed file, largest change first.
///
/// Only `max_rows` rows are listed; whatever is left is folded into a single row, so the table
/// stays readable on a pull request that touches dozens of files. The total always covers every
/// counted file, including the folded ones. A row is left out when only blank lines changed in it
/// and they do not count.
pub(super) fn change_table(
    files: &[FileAnalysis],
    config: &Config,
    max_rows: NonZeroUsize,
    count_blank_lines: bool,
) -> Option<String> {
    let mut rows: BTreeMap<RowName, ChangeLineCounts> = BTreeMap::new();
    let mut total = ChangeLineCounts::default();
    for file in files.iter().filter(|file| !file.excluded_from_size) {
        let Some(line_counts) = file.reported_line_counts() else {
            continue;
        };
        total = total + line_counts;
        if file.areas.is_empty() {
            let row = rows
                .entry(RowName::File(
                    file.change.current_path().as_str().to_owned(),
                ))
                .or_default();
            *row = *row + line_counts;
        }
        for area in &file.areas {
            for area_label in config.area_labels(area) {
                let row_name = match area_label {
                    AreaLabel::Group {
                        language: _,
                        group: _,
                    } => RowName::Group {
                        label: area_label.name(),
                    },
                    AreaLabel::Package {
                        language,
                        labels: _,
                        name: _,
                    } => RowName::Package {
                        label: area_label.name(),
                        language,
                    },
                };
                let row = rows.entry(row_name).or_default();
                *row = *row + line_counts;
            }
        }
    }
    rows.retain(|_, counts| {
        counts.changed_lines(count_blank_lines) > 0 || counts.blank == LineDelta::default()
    });
    if rows.is_empty() {
        return None;
    }

    let mut rows: Vec<(RowName, ChangeLineCounts)> = rows.into_iter().collect();
    rows.sort_by(|(left_name, left_counts), (right_name, right_counts)| {
        right_counts
            .changed_lines(count_blank_lines)
            .cmp(&left_counts.changed_lines(count_blank_lines))
            .then_with(|| left_name.cmp(right_name))
    });
    let (shown, folded) = rows.split_at(rows.len().min(max_rows.get()));

    let columns = config.publish.columns;
    let format_row = |name: String, counts: ChangeLineCounts| {
        let TableRowCounts {
            production,
            tests,
            docs,
            comments,
            other,
        } = counts.table_row(columns, count_blank_lines);
        format!(
            "| {name} | {} | {} | {} | {} | {} |",
            line_delta(production),
            line_delta(tests),
            line_delta(docs),
            line_delta(comments),
            line_delta(other)
        )
    };
    let mut lines = vec![
        "| | Prod | Tests | Docs | Comments | Other |".to_owned(),
        "|---|---:|---:|---:|---:|---:|".to_owned(),
    ];
    lines.extend(
        shown
            .iter()
            .map(|(name, counts)| format_row(name.rendered(), *counts)),
    );
    if !folded.is_empty() {
        let folded_counts = folded
            .iter()
            .fold(ChangeLineCounts::default(), |total, (_, counts)| {
                total + *counts
            });
        lines.push(format_row(folded_label(folded), folded_counts));
    }
    let total_row = total.table_row(columns, count_blank_lines);
    lines.push(format!(
        "| **Total** | **{}** | **{}** | **{}** | **{}** | **{}** |",
        line_delta(total_row.production),
        line_delta(total_row.tests),
        line_delta(total_row.docs),
        line_delta(total_row.comments),
        line_delta(total_row.other)
    ));
    Some(lines.join("\n"))
}

/// Names the rows that did not fit, for example `_2 more crates, 1 more group, 5 more files_`.
fn folded_label(folded: &[(RowName, ChangeLineCounts)]) -> String {
    let count = |is_counted: &dyn Fn(&RowName) -> bool| {
        folded.iter().filter(|(name, _)| is_counted(name)).count()
    };
    let mut counts_by_noun: Vec<(&'static str, usize)> = Vec::new();
    let mut add = |noun: &'static str, count: usize| {
        if count == 0 {
            return;
        }
        if let Some((_, existing)) = counts_by_noun
            .iter_mut()
            .find(|(existing_noun, _)| *existing_noun == noun)
        {
            *existing += count;
        } else {
            counts_by_noun.push((noun, count));
        }
    };
    for counted in PackageLanguage::ALL {
        let packages = count(
            &|name| matches!(name, RowName::Package { label: _, language } if *language == counted),
        );
        add(counted.package_noun(), packages);
    }
    add(
        "group",
        count(&|name| matches!(name, RowName::Group { label: _ })),
    );
    add("file", count(&|name| matches!(name, RowName::File(_))));
    let parts: Vec<String> = counts_by_noun
        .into_iter()
        .map(|(noun, count)| more(count, noun))
        .collect();
    format!("_{}_", parts.join(", "))
}

fn more(count: usize, noun: &str) -> String {
    if count == 1 {
        format!("{count} more {noun}")
    } else {
        format!("{count} more {noun}s")
    }
}

/// The settings behind the labels and the table, limited to what applies to this change.
pub(super) fn counting_explanation(
    report: &AnalysisReport,
    EvaluationPlan {
        desired_labels: _,
        size,
        findings,
    }: &EvaluationPlan,
    rules: &RulesConfig,
    columns: TableColumnMapping,
    count_blank_lines: bool,
    capabilities: RenderCapabilities,
) -> Option<String> {
    let size = size
        .as_ref()
        .map(|size| size_explanation(size, rules.size.multipliers.customized(count_blank_lines)));
    let findings = findings.iter().map(|finding| match finding {
        Finding::MissingTests { min_prod_lines, .. } => format!(
            "{}: more than {} changed without test changes",
            code_span(rules.missing_tests.label.as_str()),
            format_count(*min_prod_lines, "production line")
        ),
    });
    let explanations: Vec<String> = size
        .into_iter()
        .chain(findings)
        .chain(other_breakdown(report, columns, count_blank_lines))
        .chain(not_counted(report, count_blank_lines))
        .collect();
    (!explanations.is_empty())
        .then(|| collapsible_list("How this was counted", &explanations, capabilities))
}

/// The non-zero sub-buckets that roll up into the table's `Other` column.
fn other_breakdown(
    report: &AnalysisReport,
    columns: TableColumnMapping,
    count_blank_lines: bool,
) -> Option<String> {
    let ChangeLineCounts {
        production: _,
        test: _,
        documentation: _,
        ci,
        tooling,
        examples,
        benches,
        comment: _,
        blank,
    } = report.line_totals_counted_for_size();
    let mut parts: Vec<String> = [
        (
            "examples",
            (columns.examples == TableColumn::Other).then_some(examples),
        ),
        (
            "benches",
            (columns.benches == TableColumn::Other).then_some(benches),
        ),
        ("ci", Some(ci)),
        ("tooling", Some(tooling)),
    ]
    .into_iter()
    .filter_map(|(name, delta)| {
        let delta = delta?;
        (delta != LineDelta::default()).then(|| format!("{} {name}", line_delta(delta)))
    })
    .collect();
    if count_blank_lines && blank != LineDelta::default() {
        parts.push(format!("{} blank", line_delta(blank)));
    }
    (!parts.is_empty()).then(|| format!("Other: {}", parts.join(", ")))
}

fn size_explanation(
    SizeAssessment {
        counted_lines,
        weighted_lines,
        label,
    }: &SizeAssessment,
    multipliers: Vec<(&'static str, SizeMultiplier)>,
) -> String {
    let label = code_span(label.as_str());
    let changed_lines = format_count(*counted_lines, "changed line");
    if multipliers.is_empty() {
        return format!("{label}: {changed_lines}");
    }
    let multipliers: Vec<String> = multipliers
        .into_iter()
        .map(|(name, multiplier)| format!("{} {multiplier}", code_span(name)))
        .collect();
    format!(
        "{label}: {changed_lines}, weighted to {weighted_lines} ({})",
        multipliers.join(", ")
    )
}

/// What the change table and the size label leave out, for example
/// ``Not counted: 2 blank lines, `Cargo.lock` ``.
fn not_counted(report: &AnalysisReport, count_blank_lines: bool) -> Option<String> {
    let blank_lines = report.line_totals_counted_for_size().blank.changed_lines();
    let excluded_files = report
        .files
        .iter()
        .filter(|file| file.excluded_from_size)
        .map(|file| code_span(file.change.current_path().as_str()));
    let not_counted: Vec<String> = (blank_lines > 0 && !count_blank_lines)
        .then(|| format_count(blank_lines, "blank line"))
        .into_iter()
        .chain(excluded_files)
        .collect();
    (!not_counted.is_empty()).then(|| format!("Not counted: {}", not_counted.join(", ")))
}

fn format_count(count: u32, noun: &str) -> String {
    if count == 1 {
        format!("{count} {noun}")
    } else {
        format!("{count} {noun}s")
    }
}

fn collapsible_list(
    title: &str,
    items: &[String],
    RenderCapabilities {
        callouts: _,
        collapsible_sections,
    }: RenderCapabilities,
) -> String {
    let list = items
        .iter()
        .map(|item| format!("- {item}"))
        .collect::<Vec<_>>()
        .join("\n");
    if collapsible_sections {
        format!("<details>\n<summary>{title}</summary>\n\n{list}\n\n</details>")
    } else {
        format!("**{title}**\n\n{list}")
    }
}

pub(super) fn parse_notices(
    files: &[FileAnalysis],
    capabilities: RenderCapabilities,
) -> Option<String> {
    let notices: Vec<String> = files
        .iter()
        .flat_map(|file| {
            let notices: &[ParseNotice] = match &file.content {
                AnalyzedContent::Binary => &[],
                AnalyzedContent::Text {
                    analyzer: _,
                    line_counts: _,
                    parse_notices,
                } => parse_notices,
            };
            notices.iter().map(move |ParseNotice { side, message }| {
                let side = match side {
                    RevisionSide::Base => "base",
                    RevisionSide::Head => "head",
                };
                format!(
                    "{} ({side}): {message}",
                    code_span(file.change.current_path().as_str())
                )
            })
        })
        .collect();
    (!notices.is_empty()).then(|| collapsible_list("Parse notices", &notices, capabilities))
}
