use std::collections::BTreeMap;
use std::num::NonZeroUsize;

use groma_model::{
    AnalysisReport, AnalyzedContent, Area, BodyMarker, CalloutSyntax, ChangeLineCounts,
    FileAnalysis, Finding, LabelName, LabelPrefix, LineDelta, ParseNotice, RenderCapabilities,
    RevisionSide, Severity,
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

/// What a row of the change table stands for: a crate, aggregating every file it owns, or a
/// single file that no crate owns.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum RowName {
    Crate(String),
    File(String),
}

impl RowName {
    fn rendered(&self) -> String {
        match self {
            Self::Crate(label) => code_span(label),
            Self::File(path) => code_span(path),
        }
    }
}

/// The changed lines per crate and per unattributed file, largest change first.
///
/// Only `max_rows` rows are listed; whatever is left is folded into a single row, so the table
/// stays readable on a pull request that touches dozens of files. The total always covers every
/// counted file, including the folded ones. A row is left out when only blank lines changed in it
/// and they do not count.
pub(super) fn change_table(
    files: &[FileAnalysis],
    crate_label_prefix: &LabelPrefix,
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
            let Area::Crate { crate_name } = area;
            let row = rows
                .entry(RowName::Crate(format!(
                    "{}{crate_name}",
                    crate_label_prefix.as_str()
                )))
                .or_default();
            *row = *row + line_counts;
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

    let format_row = |name: String, counts: ChangeLineCounts| {
        format!(
            "| {name} | {} | {} | {} | {} |",
            line_delta(counts.production),
            line_delta(counts.test),
            line_delta(counts.documentation),
            line_delta(counts.other(count_blank_lines))
        )
    };
    let mut lines = vec![
        "| | Prod | Tests | Docs | Other |".to_owned(),
        "|---|---:|---:|---:|---:|".to_owned(),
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
    lines.push(format!(
        "| **Total** | **{}** | **{}** | **{}** | **{}** |",
        line_delta(total.production),
        line_delta(total.test),
        line_delta(total.documentation),
        line_delta(total.other(count_blank_lines))
    ));
    Some(lines.join("\n"))
}

/// Names the rows that did not fit, for example `_2 more crates, 5 more files_`.
fn folded_label(folded: &[(RowName, ChangeLineCounts)]) -> String {
    let crates = folded
        .iter()
        .filter(|(name, _)| matches!(name, RowName::Crate(_)))
        .count();
    let files = folded.len() - crates;
    let mut parts = Vec::new();
    if crates > 0 {
        parts.push(more(crates, "crate"));
    }
    if files > 0 {
        parts.push(more(files, "file"));
    }
    format!("_{}_", parts.join(", "))
}

fn more(count: usize, noun: &str) -> String {
    if count == 1 {
        format!("{count} more {noun}")
    } else {
        format!("{count} more {noun}s")
    }
}

/// What the change table and the size label leave out, for example
/// ``_Not counted: 2 blank lines, `Cargo.lock`_``.
pub(super) fn not_counted(report: &AnalysisReport, count_blank_lines: bool) -> Option<String> {
    let blank_lines = report.line_totals_counted_for_size().blank.changed_lines();
    let blank_lines = match blank_lines {
        _ if count_blank_lines => None,
        0 => None,
        1 => Some("1 blank line".to_owned()),
        count => Some(format!("{count} blank lines")),
    };
    let excluded_files = report
        .files
        .iter()
        .filter(|file| file.excluded_from_size)
        .map(|file| code_span(file.change.current_path().as_str()));
    let not_counted: Vec<String> = blank_lines.into_iter().chain(excluded_files).collect();
    (!not_counted.is_empty()).then(|| format!("_Not counted: {}_", not_counted.join(", ")))
}

pub(super) fn parse_notices(
    files: &[FileAnalysis],
    RenderCapabilities {
        callouts: _,
        collapsible_sections,
    }: RenderCapabilities,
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
                    "- {} ({side}): {message}",
                    code_span(file.change.current_path().as_str())
                )
            })
        })
        .collect();
    if notices.is_empty() {
        return None;
    }
    let list = notices.join("\n");
    Some(if collapsible_sections {
        format!("<details>\n<summary>Parse notices</summary>\n\n{list}\n\n</details>")
    } else {
        format!("**Parse notices**\n\n{list}")
    })
}
