use groma_model::{
    AnalysisReport, Config, EvaluationPlan, PublishConfig, RenderCapabilities, ReviewMetadata,
    WorkspaceConfig,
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
        desired_labels: _,
        size: _,
        findings,
    } = evaluation;
    let ReviewMetadata {
        body: _,
        labels: _,
        stack: _,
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
        rules,
        publish:
            PublishConfig {
                comment_marker,
                create_missing_labels: _,
                max_comment_bytes,
                max_table_rows,
                show_logo,
                count_blank_lines,
            },
    } = config;

    // The labels and the stack position are left out: GitHub already shows both on the pull
    // request. What is left is what only groma knows, with the icon as a sign-off.
    let mut sections: Vec<(Importance, String)> = findings
        .iter()
        .map(|finding| {
            (
                Importance::Essential,
                sections::finding(finding, capabilities),
            )
        })
        .collect();
    sections.extend(
        sections::change_table(
            files,
            crate_label_prefix,
            *max_table_rows,
            *count_blank_lines,
        )
        .map(|table| (Importance::Supporting, table)),
    );
    sections.extend(
        sections::counting_explanation(report, evaluation, rules, *count_blank_lines, capabilities)
            .map(|explanation| (Importance::Supporting, explanation)),
    );
    sections.extend(
        sections::parse_notices(files, capabilities).map(|notices| (Importance::Optional, notices)),
    );
    if *show_logo {
        sections.push((Importance::Essential, sections::logo()));
    }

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
