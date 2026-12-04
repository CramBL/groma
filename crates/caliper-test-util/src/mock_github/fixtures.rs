use serde_json::{Value, json};

#[derive(Debug, bon::Builder)]
pub struct MockPullRequest {
    #[builder(into)]
    head: String,
    #[builder(into)]
    base_reference: String,
    #[builder(default)]
    labels: Vec<&'static str>,
    #[builder(default = "Pull request description")]
    body: &'static str,
    stack: Option<MockStack>,
}

#[derive(Clone, Copy, Debug)]
pub struct MockStack {
    pub position: u32,
    pub size: u32,
    pub trunk_reference: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub struct MockComment {
    pub id: u64,
    pub body: &'static str,
    pub author: MockCommentAuthor,
}

#[derive(Clone, Copy, Debug)]
pub enum MockCommentAuthor {
    Bot,
    Person,
}

impl MockPullRequest {
    pub(super) fn to_json(&self) -> Value {
        let Self {
            head,
            base_reference,
            labels,
            body,
            stack,
        } = self;
        json!({
            "body": body,
            "labels": labels.iter().map(|name| json!({ "name": name })).collect::<Vec<_>>(),
            "base": { "ref": base_reference },
            "head": { "sha": head },
            "stack": stack.map(|MockStack { position, size, trunk_reference }| json!({
                "position": position,
                "size": size,
                "base": { "ref": trunk_reference },
            })),
        })
    }
}

impl MockComment {
    pub(super) fn to_json(self) -> Value {
        let Self { id, body, author } = self;
        let account_type = match author {
            MockCommentAuthor::Bot => "Bot",
            MockCommentAuthor::Person => "User",
        };
        json!({ "id": id, "body": body, "user": { "type": account_type } })
    }
}
