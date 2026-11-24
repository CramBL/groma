use caliper_model::{
    CommentAction, CommentPlan, Config, EvaluationPlan, ExistingComment, ForgeState,
    LabelDefinition, LabelName, LabelPlan, PublishConfig, PublishDecision, PublishPlan,
    ResolvedRevision, RevisionRange, StaleAnalysis,
};

use super::managed_labels::ManagedLabels;

#[bon::builder]
#[tracing::instrument(skip_all)]
pub fn build_publish_plan(
    analyzed_range: &RevisionRange,
    evaluation: &EvaluationPlan,
    rendered_comment: String,
    forge_state: &ForgeState,
    trusted_config: &Config,
) -> PublishDecision {
    let RevisionRange {
        base_source: _,
        merge_base:
            ResolvedRevision {
                reference: analyzed_base_reference,
                id: _,
            },
        head:
            ResolvedRevision {
                reference: _,
                id: analyzed_head_revision,
            },
    } = analyzed_range;
    let ForgeState {
        base_reference: current_base_reference,
        head_revision: current_head_revision,
        review_labels,
        repository_labels,
        sticky_comment,
    } = forge_state;

    if analyzed_base_reference != current_base_reference
        || analyzed_head_revision != current_head_revision
    {
        return PublishDecision::SkipStale {
            staleness: StaleAnalysis {
                analyzed_base_reference: analyzed_base_reference.clone(),
                current_base_reference: current_base_reference.clone(),
                analyzed_head_revision: analyzed_head_revision.clone(),
                current_head_revision: current_head_revision.clone(),
            },
        };
    }

    let Config {
        schema_version: _,
        workspace: _,
        paths: _,
        rust: _,
        rules: _,
        publish:
            PublishConfig {
                comment_marker: _,
                create_missing_labels,
                max_comment_bytes: _,
            },
    } = trusted_config;

    PublishDecision::Apply {
        plan: PublishPlan {
            labels: plan_labels(
                evaluation,
                review_labels,
                repository_labels,
                &ManagedLabels::from_trusted_config(trusted_config),
                *create_missing_labels,
            ),
            comment: plan_comment(rendered_comment, sticky_comment.as_ref()),
        },
    }
}

fn plan_labels(
    EvaluationPlan {
        desired_labels,
        size: _,
        findings: _,
    }: &EvaluationPlan,
    review_labels: &[LabelName],
    repository_labels: &[LabelName],
    managed_labels: &ManagedLabels,
    create_missing_labels: bool,
) -> LabelPlan {
    let mut allowed_desired: Vec<LabelDefinition> = Vec::new();
    let mut rejected_by_allowlist = Vec::new();
    for LabelDefinition {
        name,
        color: _,
        description: _,
    } in desired_labels
    {
        match managed_labels.trusted_definition(name) {
            Some(trusted_definition) => {
                if !allowed_desired.contains(&trusted_definition) {
                    allowed_desired.push(trusted_definition);
                }
            }
            None => {
                if !rejected_by_allowlist.contains(name) {
                    rejected_by_allowlist.push(name.clone());
                }
            }
        }
    }
    let is_desired = |label: &LabelName| {
        allowed_desired.iter().any(
            |LabelDefinition {
                 name,
                 color: _,
                 description: _,
             }| name == label,
        )
    };

    let (kept, added): (Vec<&LabelDefinition>, Vec<&LabelDefinition>) =
        allowed_desired.iter().partition(
            |LabelDefinition {
                 name,
                 color: _,
                 description: _,
             }| review_labels.contains(name),
        );
    let to_create = if create_missing_labels {
        added
            .iter()
            .filter(
                |LabelDefinition {
                     name,
                     color: _,
                     description: _,
                 }| !repository_labels.contains(name),
            )
            .map(|definition| (*definition).clone())
            .collect()
    } else {
        Vec::new()
    };
    let label_names = |definitions: Vec<&LabelDefinition>| {
        definitions
            .into_iter()
            .map(
                |LabelDefinition {
                     name,
                     color: _,
                     description: _,
                 }| name.clone(),
            )
            .collect()
    };

    LabelPlan {
        to_create,
        to_add: label_names(added),
        to_remove: review_labels
            .iter()
            .filter(|label| managed_labels.is_managed(label) && !is_desired(label))
            .cloned()
            .collect(),
        kept_managed: label_names(kept),
        untouched_manual: review_labels
            .iter()
            .filter(|label| !managed_labels.is_managed(label))
            .cloned()
            .collect(),
        rejected_by_allowlist,
    }
}

fn plan_comment(rendered_comment: String, sticky_comment: Option<&ExistingComment>) -> CommentPlan {
    let action = match sticky_comment {
        None => CommentAction::Create,
        Some(ExistingComment { id, body }) if *body == rendered_comment => {
            CommentAction::NoOp { comment_id: *id }
        }
        Some(ExistingComment { id, body: _ }) => CommentAction::Update { comment_id: *id },
    };
    CommentPlan {
        action,
        body: rendered_comment,
    }
}
