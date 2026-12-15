use serde::Deserialize;

#[derive(Deserialize)]
pub(super) struct ErrorResponse {
    pub(super) message: Option<String>,
    #[serde(default)]
    pub(super) errors: Vec<ValidationError>,
}

#[derive(Deserialize)]
pub(super) struct ValidationError {
    pub(super) resource: Option<String>,
    pub(super) field: Option<String>,
    pub(super) code: String,
    pub(super) message: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct PullRequestResponse {
    pub(super) body: Option<String>,
    pub(super) labels: Vec<LabelResponse>,
    pub(super) base: BranchResponse,
    pub(super) head: HeadResponse,
    pub(super) stack: Option<StackResponse>,
}

#[derive(Deserialize)]
pub(super) struct LabelResponse {
    pub(super) name: String,
}

#[derive(Deserialize)]
pub(super) struct BranchResponse {
    #[serde(rename = "ref")]
    pub(super) reference: String,
}

#[derive(Deserialize)]
pub(super) struct HeadResponse {
    pub(super) sha: String,
}

#[derive(Deserialize)]
pub(super) struct StackResponse {
    pub(super) position: u32,
    pub(super) size: u32,
    pub(super) base: BranchResponse,
}

#[derive(Deserialize)]
pub(super) struct CommentResponse {
    pub(super) id: u64,
    pub(super) body: Option<String>,
    pub(super) user: Option<UserResponse>,
}

#[derive(Deserialize)]
pub(super) struct UserResponse {
    #[serde(rename = "type")]
    pub(super) account_type: String,
}
