use std::collections::BTreeMap;

use groma_model::{
    AnalyzedContent, Area, BodyMarker, CalloutSyntax, FileAnalysis, Finding, LabelDefinition,
    LabelName, LabelPrefix, LineCounts, ParseNotice, RenderCapabilities, ReviewStack, RevisionSide,
    Severity, SizeAssessment,
};

use super::formatting::{code_span, either_or, line_delta};

const LOGO_LIGHT_URL: &str =
    "https://raw.githubusercontent.com/CramBL/groma/trunk/artwork/groma-mark-light.svg";
const LOGO_DARK_URL: &str =
    "https://raw.githubusercontent.com/CramBL/groma/trunk/artwork/groma-mark-dark.svg";
const LOGO_LINK: &str = "https://github.com/CramBL/groma";
const LOGO_ALT: &str = "groma";
const LOGO_HEIGHT_PIXELS: u32 = 24;

/// A small logo that links to its project, so a reader who likes the comment can find it.
pub(super) fn logo() -> String {
    format!(
        r#"<a href="{LOGO_LINK}"><picture><source media="(prefers-color-scheme: dark)" srcset="{LOGO_DARK_URL}"><img src="{LOGO_LIGHT_URL}" alt="{LOGO_ALT}" height="{LOGO_HEIGHT_PIXELS}"></picture></a>"#
    )
}

pub(super) fn overview(
    size: Option<&SizeAssessment>,
    desired_labels: &[LabelDefinition],
    crate_label_prefix: &LabelPrefix,
) -> Option<String> {
    let size_label = size.map(
        |SizeAssessment {
             counted_lines: _,
             label,
         }| label,
    );
    let crate_labels = desired_labels
        .iter()
        .map(
            |LabelDefinition {
                 name,
                 color: _,
                 description: _,
             }| name,
        )
        .filter(|name| name.as_str().starts_with(crate_label_prefix.as_str()));
    let labels: Vec<String> = size_label
        .into_iter()
        .chain(crate_labels)
        .map(|label| code_span(label.as_str()))
        .collect();
    (!labels.is_empty()).then(|| labels.join(", "))
}

pub(super) fn stack(
    ReviewStack {
        position,
        size,
        parent_reference,
        trunk_reference,
    }: &ReviewStack,
) -> String {
    let stack_line = format!(
        "**Stack:** PR {position} of {size}, based on {}",
        code_span(parent_reference)
    );
    if parent_reference == trunk_reference {
        stack_line
    } else {
        format!("{stack_line}, lands in {}", code_span(trunk_reference))
    }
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

pub(super) fn area_table(
    files: &[FileAnalysis],
    crate_label_prefix: &LabelPrefix,
) -> Option<String> {
    let mut rows: BTreeMap<Option<String>, LineCounts> = BTreeMap::new();
    for file in files.iter().filter(|file| !file.excluded_from_size) {
        let AnalyzedContent::Text {
            analyzer: _,
            line_counts,
            parse_notices: _,
        } = &file.content
        else {
            continue;
        };
        let row_names: Vec<Option<String>> = if file.areas.is_empty() {
            vec![None]
        } else {
            file.areas
                .iter()
                .map(|area| match area {
                    Area::Crate { crate_name } => {
                        Some(format!("{}{crate_name}", crate_label_prefix.as_str()))
                    }
                })
                .collect()
        };
        for row_name in row_names {
            let row = rows.entry(row_name).or_default();
            *row = *row + *line_counts;
        }
    }
    if rows.is_empty() {
        return None;
    }
    let total = rows
        .values()
        .copied()
        .fold(LineCounts::default(), |total, counts| total + counts);
    let format_row = |name: String,
                      LineCounts {
                          production,
                          test,
                          documentation,
                          comment_or_blank,
                      }: LineCounts| {
        format!(
            "| {name} | {} | {} | {} | {} |",
            line_delta(production),
            line_delta(test),
            line_delta(documentation),
            line_delta(comment_or_blank)
        )
    };
    let mut lines = vec![
        "| Area | Prod | Tests | Docs | Other |".to_owned(),
        "|---|---:|---:|---:|---:|".to_owned(),
    ];
    lines.extend(rows.into_iter().map(|(name, counts)| {
        format_row(
            name.map_or_else(|| "-".to_owned(), |name| code_span(&name)),
            counts,
        )
    }));
    let LineCounts {
        production,
        test,
        documentation,
        comment_or_blank,
    } = total;
    lines.push(format!(
        "| **Total** | **{}** | **{}** | **{}** | **{}** |",
        line_delta(production),
        line_delta(test),
        line_delta(documentation),
        line_delta(comment_or_blank)
    ));
    Some(lines.join("\n"))
}

pub(super) fn excluded_from_size(files: &[FileAnalysis]) -> Option<String> {
    let excluded: Vec<String> = files
        .iter()
        .filter(|file| file.excluded_from_size)
        .map(|file| code_span(file.change.current_path().as_str()))
        .collect();
    (!excluded.is_empty())
        .then(|| format!("_Excluded from size calculation: {}_", excluded.join(", ")))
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
