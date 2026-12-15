use er::{Er, ErResult};
use groma_model::{
    CommentMarker, CommentPlan, ExistingComment, ForgeDialect, ForgeReview, LabelName, LabelPlan,
    RepositoryPath, ReviewTarget,
};

pub trait ForgeClient: Send + Sync {
    fn forge_dialect(&self) -> ForgeDialect;

    fn get_review(
        &self,
        target: &ReviewTarget,
    ) -> impl Future<Output = ErResult<ForgeReview, GetReviewError>> + Send;

    fn list_repository_labels(
        &self,
        repository: &RepositoryPath,
    ) -> impl Future<Output = ErResult<Vec<LabelName>, ListRepositoryLabelsError>> + Send;

    fn find_sticky_comment(
        &self,
        target: &ReviewTarget,
        marker: &CommentMarker,
    ) -> impl Future<Output = ErResult<Option<ExistingComment>, FindStickyCommentError>> + Send;

    fn apply_label_plan(
        &self,
        target: &ReviewTarget,
        plan: &LabelPlan,
    ) -> impl Future<Output = ErResult<(), ApplyLabelPlanError>> + Send;

    fn apply_comment_plan(
        &self,
        target: &ReviewTarget,
        plan: &CommentPlan,
    ) -> impl Future<Output = ErResult<(), ApplyCommentPlanError>> + Send;
}

#[derive(Er)]
pub struct GetReviewError {
    pub target: ReviewTarget,
}

#[derive(Er)]
pub struct ListRepositoryLabelsError {
    pub repository: RepositoryPath,
}

#[derive(Er)]
pub struct FindStickyCommentError {
    pub target: ReviewTarget,
}

#[derive(Er)]
pub enum ApplyLabelPlanError {
    Create {
        target: ReviewTarget,
        label: LabelName,
    },
    Add {
        target: ReviewTarget,
        labels: Vec<LabelName>,
    },
    Remove {
        target: ReviewTarget,
        label: LabelName,
    },
}

#[derive(Er)]
pub struct ApplyCommentPlanError {
    pub target: ReviewTarget,
}
