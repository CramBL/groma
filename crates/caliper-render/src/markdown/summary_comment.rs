use caliper_model::{
    AnalysisReport, AnalyzedContent, Config, EvaluationPlan, LineCounts, PublishConfig,
    RenderCapabilities, ReviewMetadata, WorkspaceConfig,
};

use super::sections;

const OMISSION_NOTE: &str = "_Some details were omitted to fit the comment size limit._";

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Importance {
    Optional,
    Supporting,
    Essential,
}

#[bon::builder]
pub fn render_summary_comment(
    report: &AnalysisReport,
    evaluation: &EvaluationPlan,
    review_metadata: &ReviewMetadata,
    config: &Config,
    capabilities: RenderCapabilities,
) -> String {
    let AnalysisReport {
        generated_at: _,
        range: _,
        files,
    } = report;
    let EvaluationPlan {
        desired_labels,
        size,
        findings,
    } = evaluation;
    let ReviewMetadata {
        body: _,
        labels: _,
        stack,
    } = review_metadata;
    let Config {
        schema_version: _,
        workspace:
            WorkspaceConfig {
                auto_discover_cargo: _,
                crate_label_prefix,
                crate_label_color: _,
            },
        paths: _,
        rust: _,
        rules: _,
        publish:
            PublishConfig {
                comment_marker,
                bootstrap_missing_labels: _,
                max_comment_bytes,
            },
    } = config;

    let totals = files
        .iter()
        .filter(|file| !file.excluded_from_size)
        .filter_map(|file| match &file.content {
            AnalyzedContent::Binary => None,
            AnalyzedContent::Text {
                analyzer: _,
                line_counts,
                parse_notices: _,
            } => Some(*line_counts),
        })
        .fold(LineCounts::default(), |total, line_counts| {
            total + line_counts
        });

    let mut sections: Vec<(Importance, String)> = vec![(
        Importance::Essential,
        sections::overview(size.as_ref(), totals, desired_labels, crate_label_prefix),
    )];
    sections.extend(
        stack
            .as_ref()
            .map(|stack| (Importance::Essential, sections::stack(stack))),
    );
    sections.extend(findings.iter().map(|finding| {
        (
            Importance::Essential,
            sections::finding(finding, capabilities),
        )
    }));
    sections.extend(
        sections::area_table(files, crate_label_prefix)
            .map(|table| (Importance::Supporting, table)),
    );
    sections.extend(sections::excluded_from_size(files).map(|line| (Importance::Supporting, line)));
    sections.extend(
        sections::parse_notices(files, capabilities).map(|notices| (Importance::Optional, notices)),
    );

    fit_to_budget(comment_marker.as_str(), sections, max_comment_bytes.get())
}

fn fit_to_budget(
    marker: &str,
    mut sections: Vec<(Importance, String)>,
    max_bytes: usize,
) -> String {
    let assemble = |sections: &[(Importance, String)], omitted: bool| {
        std::iter::once(marker)
            .chain(sections.iter().map(|(_, section)| section.as_str()))
            .chain(omitted.then_some(OMISSION_NOTE))
            .collect::<Vec<_>>()
            .join("\n\n")
            + "\n"
    };
    let mut omitted = false;
    loop {
        let body = assemble(&sections, omitted);
        if body.len() <= max_bytes {
            return body;
        }
        let least_important = sections
            .iter()
            .enumerate()
            .filter(|(_, (importance, _))| *importance != Importance::Essential)
            .min_by_key(|(index, (importance, _))| (*importance, std::cmp::Reverse(*index)))
            .map(|(index, _)| index);
        match least_important {
            Some(index) => {
                sections.remove(index);
                omitted = true;
            }
            None => return truncate_to_char_boundary(body, max_bytes),
        }
    }
}

fn truncate_to_char_boundary(mut body: String, max_bytes: usize) -> String {
    let boundary = body.floor_char_boundary(max_bytes);
    body.truncate(boundary);
    body
}
