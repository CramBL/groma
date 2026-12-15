use serde_json::{Value, json};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::{MockComment, MockPullRequest};

#[derive(Debug)]
pub struct MockGitHub {
    server: MockServer,
    repository: &'static str,
}

impl MockGitHub {
    pub async fn start(repository: &'static str) -> Self {
        Self {
            server: MockServer::start().await,
            repository,
        }
    }

    pub fn api_url(&self) -> String {
        self.server.uri()
    }

    pub async fn pull_request(&self, number: u64, pull_request: &MockPullRequest) {
        self.respond_to_get(&format!("pulls/{number}"), pull_request.to_json())
            .await;
    }

    pub async fn repository_labels(&self, labels: &[&str]) {
        let labels: Vec<Value> = labels.iter().map(|name| json!({ "name": name })).collect();
        self.respond_to_get("labels", Value::Array(labels)).await;
    }

    pub async fn comments(&self, number: u64, comments: &[MockComment]) {
        let comments: Vec<Value> = comments.iter().map(MockComment::to_json).collect();
        self.respond_to_get(&format!("issues/{number}/comments"), Value::Array(comments))
            .await;
    }

    pub async fn respond_to_path(
        &self,
        http_method: &str,
        relative_path: &str,
        status: u16,
        body: Value,
    ) {
        Mock::given(method(http_method))
            .and(path(self.repository_path(relative_path)))
            .respond_with(ResponseTemplate::new(status).set_body_json(body))
            .mount(&self.server)
            .await;
    }

    pub async fn respond_to_writes(&self, status: u16) {
        for write_method in ["POST", "PATCH", "DELETE"] {
            Mock::given(method(write_method))
                .respond_with(ResponseTemplate::new(status).set_body_json(json!({})))
                .mount(&self.server)
                .await;
        }
    }

    pub async fn request_count(&self) -> usize {
        self.server
            .received_requests()
            .await
            .expect("mock request recording is enabled")
            .len()
    }

    pub async fn write_requests(&self) -> String {
        let requests: Vec<String> = self
            .server
            .received_requests()
            .await
            .expect("mock request recording is enabled")
            .into_iter()
            .filter(|request| request.method.as_str() != "GET")
            .map(|request| {
                format!(
                    "{} {}\n{}\n",
                    request.method,
                    request.url.path(),
                    String::from_utf8_lossy(&request.body)
                )
            })
            .collect();
        requests.concat()
    }

    async fn respond_to_get(&self, relative_path: &str, body: Value) {
        Mock::given(method("GET"))
            .and(path(self.repository_path(relative_path)))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .mount(&self.server)
            .await;
    }

    fn repository_path(&self, relative_path: &str) -> String {
        format!("/repos/{}/{relative_path}", self.repository)
    }
}
