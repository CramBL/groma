use std::num::NonZeroU32;

use er::{ErContextExt as _, ErResult, er_bail};
use groma_model::{
    CommentAction, CommentId, CommentMarker, CommentPlan, ExistingComment, ForgeDialect,
    ForgeReview, HexColor, LabelDefinition, LabelName, LabelPlan, RepositoryPath, ReviewMetadata,
    ReviewStack, ReviewTarget, RevisionId,
};
use reqwest::{Method, StatusCode, Url};
use serde_json::json;

use super::api_types::{
    BranchResponse, CommentResponse, HeadResponse, LabelResponse, PullRequestResponse,
    StackResponse, UserResponse,
};
use super::http_client::{CreateGitHubForgeError, GitHubHttpClient};
use crate::{
    ApplyCommentPlanError, ApplyLabelPlanError, FindStickyCommentError, ForgeClient,
    GetReviewError, ListRepositoryLabelsError,
};

const DEFAULT_API_BASE_URL: &str = "https://api.github.com";
const DEFAULT_LABEL_COLOR: &str = "ededed";
const PAGE_SIZE: &str = "100";

#[derive(Debug)]
pub struct GitHubForge {
    client: GitHubHttpClient,
}

#[bon::bon]
impl GitHubForge {
    #[builder]
    pub fn new(
        #[builder(default = DEFAULT_API_BASE_URL)] api_base_url: &str,
        #[builder(into)] token: String,
    ) -> ErResult<Self, CreateGitHubForgeError> {
        Ok(Self {
            client: GitHubHttpClient::new(api_base_url, token)?,
        })
    }

    fn repository_endpoint<'segment>(
        &'segment self,
        repository: &'segment RepositoryPath,
        segments: impl IntoIterator<Item = &'segment str>,
    ) -> Url {
        self.client.endpoint(
            std::iter::once("repos")
                .chain(repository.segments())
                .chain(segments),
        )
    }

    fn paginated(mut url: Url) -> Url {
        url.query_pairs_mut().append_pair("per_page", PAGE_SIZE);
        url
    }
}

impl ForgeClient for GitHubForge {
    fn forge_dialect(&self) -> ForgeDialect {
        ForgeDialect::GitHub
    }

    #[tracing::instrument(skip(self))]
    async fn get_review(&self, target: &ReviewTarget) -> ErResult<ForgeReview, GetReviewError> {
        let ReviewTarget { repository, number } = target;
        let number = number.0.to_string();
        let url = self.repository_endpoint(repository, ["pulls", number.as_str()]);
        let response = self
            .client
            .send_expecting(Method::GET, url, None, &[])
            .await
            .er(|()| target.clone())?;
        let PullRequestResponse {
            body,
            labels,
            base,
            head,
            stack,
        } = response.json().er(|()| target.clone())?;
        let BranchResponse {
            reference: base_reference,
        } = base;
        let HeadResponse { sha } = head;
        Ok(ForgeReview {
            head_revision: RevisionId::try_from(sha).er(|()| target.clone())?,
            metadata: ReviewMetadata {
                body: body.unwrap_or_default(),
                labels: label_names(labels),
                stack: stack.and_then(
                    |StackResponse {
                         position,
                         size,
                         base:
                             BranchResponse {
                                 reference: trunk_reference,
                             },
                     }| {
                        Some(ReviewStack {
                            position: NonZeroU32::new(position)?,
                            size: NonZeroU32::new(size)?,
                            parent_reference: base_reference.clone(),
                            trunk_reference,
                        })
                    },
                ),
            },
            base_reference,
        })
    }

    #[tracing::instrument(skip(self))]
    async fn list_repository_labels(
        &self,
        repository: &RepositoryPath,
    ) -> ErResult<Vec<LabelName>, ListRepositoryLabelsError> {
        let url = Self::paginated(self.repository_endpoint(repository, ["labels"]));
        let labels: Vec<LabelResponse> = self
            .client
            .get_all_pages(url)
            .await
            .er(|()| repository.clone())?;
        Ok(label_names(labels))
    }

    #[tracing::instrument(skip(self))]
    async fn find_sticky_comment(
        &self,
        target: &ReviewTarget,
        marker: &CommentMarker,
    ) -> ErResult<Option<ExistingComment>, FindStickyCommentError> {
        let ReviewTarget { repository, number } = target;
        let number = number.0.to_string();
        let url = Self::paginated(
            self.repository_endpoint(repository, ["issues", number.as_str(), "comments"]),
        );
        let comments: Vec<CommentResponse> = self
            .client
            .get_all_pages(url)
            .await
            .er(|()| target.clone())?;
        Ok(comments
            .into_iter()
            .find_map(|CommentResponse { id, body, user }| {
                let body = body?;
                let written_by_bot =
                    user.is_some_and(|UserResponse { account_type }| account_type == "Bot");
                let is_sticky_comment = written_by_bot && body.starts_with(marker.as_str());
                is_sticky_comment.then_some(ExistingComment {
                    id: CommentId(id),
                    body,
                })
            }))
    }

    #[tracing::instrument(skip(self, plan))]
    async fn apply_label_plan(
        &self,
        target: &ReviewTarget,
        plan: &LabelPlan,
    ) -> ErResult<(), ApplyLabelPlanError> {
        let LabelPlan {
            to_create,
            to_add,
            to_remove,
            kept_managed: _,
            untouched_manual: _,
        } = plan;
        let ReviewTarget { repository, number } = target;
        let number = number.0.to_string();

        for LabelDefinition {
            name,
            color,
            description,
        } in to_create
        {
            let url = self.repository_endpoint(repository, ["labels"]);
            let body = json!({
                "name": name.as_str(),
                "color": color.as_ref().map_or(DEFAULT_LABEL_COLOR, HexColor::as_str),
                "description": description.as_deref().unwrap_or_default(),
            });
            match self
                .client
                .send_expecting(Method::POST, url, Some(body), &[])
                .await
            {
                Ok(_) => {}
                // GitHub answers 422 already_exists when the label is there
                Err(error) if error.top.already_exists() => {}
                Err(error) => er_bail!(
                    ApplyLabelPlanError::create(target.clone(), name.clone()),
                    error
                ),
            }
        }

        if !to_add.is_empty() {
            let url = self.repository_endpoint(repository, ["issues", number.as_str(), "labels"]);
            let names: Vec<&str> = to_add.iter().map(LabelName::as_str).collect();
            self.client
                .send_expecting(Method::POST, url, Some(json!({ "labels": names })), &[])
                .await
                .er(|| ApplyLabelPlanError::add(target.clone(), to_add.clone()))?;
        }

        for label in to_remove {
            let url = self.repository_endpoint(
                repository,
                ["issues", number.as_str(), "labels", label.as_str()],
            );
            self.client
                .send_expecting(Method::DELETE, url, None, &[StatusCode::NOT_FOUND])
                .await
                .er(|| ApplyLabelPlanError::remove(target.clone(), label.clone()))?;
        }
        Ok(())
    }

    #[tracing::instrument(skip(self, plan))]
    async fn apply_comment_plan(
        &self,
        target: &ReviewTarget,
        plan: &CommentPlan,
    ) -> ErResult<(), ApplyCommentPlanError> {
        let CommentPlan { action, body } = plan;
        let ReviewTarget { repository, number } = target;
        let number = number.0.to_string();
        let (method, url) = match action {
            CommentAction::Create => (
                Method::POST,
                self.repository_endpoint(repository, ["issues", number.as_str(), "comments"]),
            ),
            CommentAction::Update { comment_id } => {
                let comment_id = comment_id.0.to_string();
                (
                    Method::PATCH,
                    self.repository_endpoint(
                        repository,
                        ["issues", "comments", comment_id.as_str()],
                    ),
                )
            }
            CommentAction::NoOp { comment_id: _ } => return Ok(()),
        };
        self.client
            .send_expecting(method, url, Some(json!({ "body": body })), &[])
            .await
            .er(|()| target.clone())?;
        Ok(())
    }
}

fn label_names(labels: Vec<LabelResponse>) -> Vec<LabelName> {
    labels
        .into_iter()
        .filter_map(|LabelResponse { name }| match LabelName::try_from(name) {
            Ok(label) => Some(label),
            Err(error) => {
                tracing::warn!(%error, "ignoring forge label groma cannot represent");
                None
            }
        })
        .collect()
}
