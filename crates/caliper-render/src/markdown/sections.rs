use std::collections::BTreeMap;

use caliper_model::{
    AnalyzedContent, Area, BodyMarker, CalloutSyntax, FileAnalysis, Finding, LabelDefinition,
    LabelName, LabelPrefix, LineCounts, LineDelta, ParseNotice, RenderCapabilities, ReviewStack,
    RevisionSide, Severity, SizeAssessment,
};

use super::formatting::{code_span, either_or, line_delta};

pub(super) fn overview(
    size: Option<&SizeAssessment>,
    totals: LineCounts,
    desired_labels: &[LabelDefinition],
    crate_label_prefix: &LabelPrefix,
) -> String {
    let mut parts = Vec::new();
    if let Some(SizeAssessment {
        counted_lines: _,
        label,
    }) = size
    {
        parts.push(format!("**Size:** {}", code_span(label.as_str())));
    }
    parts.push(format!("**Nature:** {}", nature(totals)));
    let area_labels: Vec<String> = desired_labels
        .iter()
        .filter(
            |LabelDefinition {
                 name,
                 color: _,
                 description: _,
             }| { name.as_str().starts_with(crate_label_prefix.as_str()) },
        )
        .map(
            |LabelDefinition {
                 name,
                 color: _,
                 description: _,
             }| code_span(name.as_str()),
        )
        .collect();
    if !area_labels.is_empty() {
        parts.push(format!("**Areas:** {}", area_labels.join(", ")));
    }
    parts.join(" | ")
}

fn nature(
    LineCounts {
        production,
        test,
        documentation,
        comment_or_blank,
    }: LineCounts,
) -> String {
    let changed = |LineDelta { added, deleted }: LineDelta| added > 0 || deleted > 0;
    let kinds: Vec<&str> = [
        (changed(production), "Production"),
        (changed(test), "Tests"),
        (changed(documentation), "Docs"),
    ]
    .into_iter()
    .filter_map(|(is_changed, kind)| is_changed.then_some(kind))
    .collect();
    match (kinds.is_empty(), changed(comment_or_blank)) {
        (false, _) => kinds.join(" + "),
        (true, true) => "Comments and formatting".to_owned(),
        (true, false) => "No line changes".to_owned(),
    }
}

pub(super) fn stack(
    ReviewStack {
        position,
        size,
        parent_reference,
        trunk_reference,
    }: &ReviewStack,
) -> String {
    format!(
        "**Stack:** {position} of {size} · based on {} · lands in {}",
        code_span(parent_reference),
        code_span(trunk_reference)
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

pub(super) fn area_table(
    files: &[FileAnalysis],
    crate_label_prefix: &LabelPrefix,
) -> Option<String> {
    let mut rows: BTreeMap<String, LineCounts> = BTreeMap::new();
    for file in files.iter().filter(|file| !file.excluded_from_size) {
        let AnalyzedContent::Text {
            analyzer: _,
            line_counts,
            parse_notices: _,
        } = &file.content
        else {
            continue;
        };
        let row_names: Vec<String> = if file.areas.is_empty() {
            vec!["(no area)".to_owned()]
        } else {
            file.areas
                .iter()
                .map(|area| match area {
                    Area::Crate { crate_name } => {
                        format!("{}{crate_name}", crate_label_prefix.as_str())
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
    lines.extend(
        rows.into_iter()
            .map(|(name, counts)| format_row(code_span(&name), counts)),
    );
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
