use groma_model::{
    AnalysisReport, AnalyzedContent, BaseRefSource, ChangeLineCounts, CommentAction, CommentPlan,
    Config, EvaluationPlan, FileAnalysis, Finding, ForgeDialect, LabelDefinition, LabelName,
    LabelPlan, LineDelta, ParseNotice, PublishConfig, PublishDecision, PublishPlan,
    ResolvedRevision, ReviewMetadata, ReviewStack, RevisionRange, RevisionSide, SchemaVersion,
    Severity, SizeAssessment, StaleAnalysis,
};

use super::attribution::{ExplainFormat, render_attribution};
use super::styles::{self, styled};

const LABEL_ACTION_WIDTH: usize = 10;
const SHORT_REVISION_LENGTH: usize = 7;

#[bon::builder]
pub fn render_terminal_report(
    heading: &str,
    report: &AnalysisReport,
    evaluation: &EvaluationPlan,
    review_metadata: &ReviewMetadata,
    publish_decision: &PublishDecision,
    config: &Config,
    config_path: &str,
    forge_dialect: ForgeDialect,
    explain: Option<ExplainFormat>,
    #[builder(default)] area_filter: &[LabelName],
) -> String {
    let Config {
        schema_version,
        workspace: _,
        paths: _,
        rust: _,
        python: _,
        typescript: _,
        c: _,
        cpp: _,
        rules: _,
        publish,
    } = config;
    let mut lines = vec![styled(styles::HEADING, heading)];
    lines.extend(context_lines(
        report,
        review_metadata,
        *schema_version,
        config_path,
        forge_dialect,
    ));
    lines.push(String::new());
    lines.extend(analysis_summary(report, evaluation, config));
    if let Some(explain) = explain {
        lines.push(String::new());
        lines.extend(render_attribution(report, config, explain, area_filter));
    }
    lines.push(String::new());
    match publish_decision {
        PublishDecision::Apply {
            plan: PublishPlan { labels, comment },
        } => {
            lines.extend(label_actions(labels));
            lines.push(String::new());
            lines.extend(warnings_and_notices(report, evaluation));
            lines.push(String::new());
            lines.extend(comment_action(comment, publish));
        }
        PublishDecision::SkipStale { staleness } => {
            lines.extend(warnings_and_notices(report, evaluation));
            lines.push(String::new());
            lines.extend(stale_skip(staleness));
        }
    }
    lines.join("\n") + "\n"
}

fn context_lines(
    AnalysisReport {
        generated_at: _,
        range,
        files: _,
    }: &AnalysisReport,
    ReviewMetadata {
        body: _,
        labels: _,
        stack,
    }: &ReviewMetadata,
    schema_version: SchemaVersion,
    config_path: &str,
    forge_dialect: ForgeDialect,
) -> Vec<String> {
    let RevisionRange {
        base_source,
        merge_base,
        head,
    } = range;
    let revision = |ResolvedRevision { reference, id }: &ResolvedRevision| {
        let short_id: String = id.as_str().chars().take(SHORT_REVISION_LENGTH).collect();
        format!("{reference} ({short_id})")
    };
    let base_source = match base_source {
        BaseRefSource::Explicit => "--base",
        BaseRefSource::GhStackMetadata => "gh-stack metadata",
        BaseRefSource::GhMergeBaseConfig => "gh merge-base config",
        BaseRefSource::DefaultBranch => "default branch",
        BaseRefSource::PullRequest => "pull request",
    };
    let schema_version = match schema_version {
        SchemaVersion::V1 => 1,
    };
    let dialect = match forge_dialect {
        ForgeDialect::GitHub => "github",
        ForgeDialect::GitLab => "gitlab",
        ForgeDialect::Forgejo => "forgejo",
    };
    let mut lines = vec![
        format!("Range:   {} .. {}", revision(merge_base), revision(head)),
        format!("Base:    from {base_source}"),
    ];
    if let Some(ReviewStack {
        position,
        size,
        parent_reference,
        trunk_reference,
    }) = stack
    {
        let stack_line = format!("Stack:   PR {position} of {size}, based on {parent_reference}");
        lines.push(if parent_reference == trunk_reference {
            stack_line
        } else {
            format!("{stack_line}, lands in {trunk_reference}")
        });
    }
    lines.push(format!("Config:  {config_path} (schema v{schema_version})"));
    lines.push(format!("Dialect: {dialect}"));
    lines
}

fn analysis_summary(
    report: &AnalysisReport,
    EvaluationPlan {
        desired_labels: _,
        size,
        findings: _,
    }: &EvaluationPlan,
    config: &Config,
) -> Vec<String> {
    let AnalysisReport {
        generated_at: _,
        range: _,
        files,
    } = report;
    let excluded: Vec<&str> = files
        .iter()
        .filter(|file| file.excluded_from_size)
        .map(|file| file.change.current_path().as_str())
        .collect();
    let files_changed = if excluded.is_empty() {
        files.len().to_string()
    } else {
        format!(
            "{} ({} excluded from size: {})",
            files.len(),
            excluded.len(),
            excluded.join(", ")
        )
    };
    let mut areas: Vec<String> = files
        .iter()
        .flat_map(
            |FileAnalysis {
                 change: _,
                 path_category: _,
                 areas,
                 excluded_from_size: _,
                 content: _,
             }| areas,
        )
        .flat_map(|area| config.area_labels(area))
        .map(|area_label| area_label.name())
        .collect();
    areas.sort();
    areas.dedup();
    let ChangeLineCounts {
        production,
        test,
        documentation,
        ci,
        tooling,
        examples,
        benches,
        comment,
        blank,
    } = report.line_totals_counted_for_size();
    let shown_when_changed = [
        ("ci", ci),
        ("tooling", tooling),
        ("examples", examples),
        ("benches", benches),
    ]
    .into_iter()
    .filter(|(_, delta)| *delta != LineDelta::default());
    let line_figures: Vec<String> = [
        ("prod", production),
        ("tests", test),
        ("docs", documentation),
    ]
    .into_iter()
    .chain(shown_when_changed)
    .chain([("comments", comment), ("blank", blank)])
    .map(|(name, delta)| format!("{} {name}", signed(delta)))
    .collect();
    let effective_size = match size {
        Some(SizeAssessment {
            counted_lines,
            weighted_lines,
            label,
        }) => {
            let noun = if *counted_lines == 1 {
                "changed line"
            } else {
                "changed lines"
            };
            if weighted_lines == counted_lines {
                format!("{counted_lines} {noun} -> {label}")
            } else {
                format!("{counted_lines} {noun}, {weighted_lines} after multipliers -> {label}")
            }
        }
        None => "size rule disabled".to_owned(),
    };
    vec![
        styled(styles::HEADING, "[Analysis Summary]"),
        format!("Files changed: {files_changed}"),
        format!(
            "Areas touched: {}",
            if areas.is_empty() {
                "(none)".to_owned()
            } else {
                areas.join(", ")
            }
        ),
        format!("Lines changed: {}", line_figures.join(" | ")),
        format!("Effective size: {effective_size}"),
    ]
}

fn signed(LineDelta { added, deleted }: LineDelta) -> String {
    format!("+{added} / -{deleted}")
}

fn label_actions(
    LabelPlan {
        to_create,
        to_add,
        to_remove,
        kept_managed,
        untouched_manual,
    }: &LabelPlan,
) -> Vec<String> {
    let mut rows: Vec<(char, &str, anstyle::Style, String, Option<String>)> = Vec::new();
    for LabelDefinition {
        name,
        color,
        description,
    } in to_create
    {
        let color = color.as_ref().map_or_else(
            || "default color".to_owned(),
            |color| format!("#{}", color.as_str()),
        );
        let note = match description {
            Some(description) => format!("({color} - {description:?})"),
            None => format!("({color})"),
        };
        rows.push(('~', "CREATE", styles::CREATE, name.to_string(), Some(note)));
    }
    let named = |labels: &[LabelName]| labels.iter().map(ToString::to_string).collect::<Vec<_>>();
    rows.extend(
        named(to_add)
            .into_iter()
            .map(|name| ('+', "ADD", styles::ADD, name, None)),
    );
    rows.extend(named(to_remove).into_iter().map(|name| {
        (
            '-',
            "REMOVE",
            styles::REMOVE,
            name,
            Some("(stale managed label)".to_owned()),
        )
    }));
    rows.extend(named(kept_managed).into_iter().map(|name| {
        (
            '=',
            "KEEP",
            styles::KEEP,
            name,
            Some("(managed label - already applied)".to_owned()),
        )
    }));
    rows.extend(named(untouched_manual).into_iter().map(|name| {
        (
            '=',
            "KEEP",
            styles::KEEP,
            name,
            Some("(manual label - untouched)".to_owned()),
        )
    }));

    let mut lines = vec![styled(styles::HEADING, "[Planned Label Actions]")];
    if rows.is_empty() {
        lines.push("  (none)".to_owned());
    }
    let name_width = rows
        .iter()
        .map(|(_, _, _, name, _)| name.chars().count())
        .max()
        .unwrap_or(0)
        .max(20);
    for (marker, action, style, name, note) in rows {
        let action = format!("{marker} {action:<LABEL_ACTION_WIDTH$}");
        let line = match note {
            Some(note) => format!("  {} {name:<name_width$} {note}", styled(style, &action)),
            None => format!("  {} {name}", styled(style, &action)),
        };
        lines.push(line);
    }
    lines
}

fn warnings_and_notices(
    AnalysisReport {
        generated_at: _,
        range: _,
        files,
    }: &AnalysisReport,
    EvaluationPlan {
        desired_labels: _,
        size: _,
        findings,
    }: &EvaluationPlan,
) -> Vec<String> {
    let mut lines = vec![styled(styles::HEADING, "[Warnings & Notices]")];
    for finding in findings {
        match finding {
            Finding::MissingTests {
                severity,
                production_lines,
                min_prod_lines,
                opt_out_labels,
                opt_out_body_markers,
            } => {
                let (marker, style) = match severity {
                    Severity::Warning => ("! WARN", styles::WARNING),
                    Severity::Info => ("i INFO", styles::NOTICE),
                };
                let LineDelta { added, deleted } = *production_lines;
                lines.push(format!(
                    "  {} [missing-tests]: {} production lines changed with 0 test lines changed",
                    styled(style, marker),
                    added.saturating_add(deleted)
                ));
                let opt_outs: Vec<String> = opt_out_labels
                    .iter()
                    .map(|label| format!("`{label}`"))
                    .chain(
                        opt_out_body_markers
                            .iter()
                            .map(|marker| format!("`{}`", marker.as_str())),
                    )
                    .collect();
                let advice = if opt_outs.is_empty() {
                    "Add tests.".to_owned()
                } else {
                    format!("Add tests or apply {}.", opt_outs.join(" / "))
                };
                lines.push(format!("    (threshold: >{min_prod_lines}). {advice}"));
            }
        }
    }
    for file in files {
        let AnalyzedContent::Text {
            analyzer: _,
            line_counts: _,
            parse_notices,
        } = &file.content
        else {
            continue;
        };
        for ParseNotice { side, message } in parse_notices {
            let side = match side {
                RevisionSide::Base => "base",
                RevisionSide::Head => "head",
            };
            lines.push(format!(
                "  {} [parse]: {} ({side}): {message}",
                styled(styles::NOTICE, "i NOTICE"),
                file.change.current_path()
            ));
        }
    }
    if lines.len() == 1 {
        lines.push("  (none)".to_owned());
    }
    lines
}

fn comment_action(
    CommentPlan { action, body }: &CommentPlan,
    PublishConfig {
        comment_marker,
        create_missing_labels: _,
        max_comment_bytes,
        max_table_rows: _,
        show_logo: _,
        count_blank_lines: _,
        columns: _,
    }: &PublishConfig,
) -> Vec<String> {
    let action = match action {
        CommentAction::Create => "CREATE sticky comment".to_owned(),
        CommentAction::Update { comment_id } => format!("UPDATE sticky comment {}", comment_id.0),
        CommentAction::NoOp { comment_id } => {
            format!("NO CHANGE to sticky comment {}", comment_id.0)
        }
    };
    let mut lines = vec![
        styled(styles::HEADING, "[Planned Comment Action]"),
        format!(
            "  Action: {action} (marker: {}, {} / {} bytes)",
            comment_marker.as_str(),
            thousands(body.len()),
            thousands(max_comment_bytes.get())
        ),
        String::new(),
        styled(styles::HEADING, "--- Rendered Comment Preview ---"),
    ];
    lines.push(body.trim_end().to_owned());
    lines.push(styled(styles::HEADING, "--- End Comment Preview ---"));
    lines
}

fn stale_skip(
    StaleAnalysis {
        analyzed_base_reference,
        current_base_reference,
        analyzed_head_revision,
        current_head_revision,
    }: &StaleAnalysis,
) -> Vec<String> {
    let mut changes = Vec::new();
    if analyzed_base_reference != current_base_reference {
        changes.push(format!(
            "base {analyzed_base_reference} -> {current_base_reference}"
        ));
    }
    if analyzed_head_revision != current_head_revision {
        changes.push(format!(
            "head {} -> {}",
            analyzed_head_revision.as_str(),
            current_head_revision.as_str()
        ));
    }
    vec![
        styled(styles::HEADING, "[Publish Skipped]"),
        format!(
            "  {} The analysis is stale: {}",
            styled(styles::WARNING, "!"),
            changes.join("; ")
        ),
        "  A run for the newer state will publish instead.".to_owned(),
    ]
}

fn thousands(value: usize) -> String {
    let digits = value.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}
