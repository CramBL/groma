use er::{Er, ErContextExt as _, ErResult};
use groma_forge::ForgeClient;
use groma_model::{
    AnalysisReport, Config, EvaluationPlan, ForgeReview, ForgeState, PublishConfig,
    PublishDecision, PublishPlan, ReviewMetadata, ReviewTarget, StaleAnalysis,
};
use groma_render::render_summary_comment;
use groma_rules::{build_publish_plan, evaluate};

pub(crate) struct ForgePublication {
    pub(crate) review_metadata: ReviewMetadata,
    pub(crate) evaluation: EvaluationPlan,
    pub(crate) publish_decision: PublishDecision,
    pub(crate) applied: bool,
}

#[derive(Er)]
pub(crate) struct PublishToForgeError {
    pub(crate) target: ReviewTarget,
}

#[bon::builder]
pub(crate) async fn publish_to_forge(
    forge: &impl ForgeClient,
    target: &ReviewTarget,
    report: &AnalysisReport,
    trusted_config: &Config,
    apply_changes: bool,
) -> ErResult<ForgePublication, PublishToForgeError> {
    let error_context = |()| target.clone();
    let Config {
        schema_version: _,
        workspace: _,
        paths: _,
        rust: _,
        python: _,
        typescript: _,
        c: _,
        cpp: _,
        rules: _,
        publish:
            PublishConfig {
                comment_marker,
                create_missing_labels: _,
                max_comment_bytes: _,
                max_table_rows: _,
                show_logo: _,
                count_blank_lines: _,
                columns: _,
            },
    } = trusted_config;

    let ForgeReview {
        base_reference,
        head_revision,
        metadata: review_metadata,
    } = forge.get_review(target).await.er(error_context)?;
    let evaluation = evaluate(report, trusted_config, &review_metadata).er(error_context)?;
    if let Some(staleness) = StaleAnalysis::detect(&report.range, &base_reference, &head_revision) {
        return Ok(ForgePublication {
            review_metadata,
            evaluation,
            publish_decision: PublishDecision::SkipStale { staleness },
            applied: false,
        });
    }
    let repository_labels = forge
        .list_repository_labels(&target.repository)
        .await
        .er(error_context)?;
    let sticky_comment = forge
        .find_sticky_comment(target, comment_marker)
        .await
        .er(error_context)?;

    let rendered_comment = render_summary_comment()
        .report(report)
        .evaluation(&evaluation)
        .review_metadata(&review_metadata)
        .config(trusted_config)
        .capabilities(forge.forge_dialect().render_capabilities())
        .call();
    let forge_state = ForgeState {
        base_reference,
        head_revision,
        review_labels: review_metadata.labels.clone(),
        repository_labels,
        sticky_comment,
    };
    let publish_decision = build_publish_plan()
        .analyzed_range(&report.range)
        .evaluation(&evaluation)
        .rendered_comment(rendered_comment)
        .forge_state(&forge_state)
        .trusted_config(trusted_config)
        .call();

    let applied = match (&publish_decision, apply_changes) {
        (
            PublishDecision::Apply {
                plan: PublishPlan { labels, comment },
            },
            true,
        ) => {
            forge
                .apply_label_plan(target, labels)
                .await
                .er(error_context)?;
            forge
                .apply_comment_plan(target, comment)
                .await
                .er(error_context)?;
            true
        }
        (PublishDecision::Apply { plan: _ }, false)
        | (PublishDecision::SkipStale { staleness: _ }, _) => false,
    };
    Ok(ForgePublication {
        review_metadata,
        evaluation,
        publish_decision,
        applied,
    })
}
