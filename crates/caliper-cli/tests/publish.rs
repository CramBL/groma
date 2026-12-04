use caliper_test_util::{CaliperOutput, TestRepository};
use serde_json::{Value, json};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const REPOSITORY: &str = "example/project";
const PULL_REQUEST_PATH: &str = "/repos/example/project/pulls/7";
const REPOSITORY_LABELS_PATH: &str = "/repos/example/project/labels";
const COMMENTS_PATH: &str = "/repos/example/project/issues/7/comments";

struct AnalyzedPullRequest {
    repository: TestRepository,
    head: String,
}

fn analyzed_stacked_pull_request() -> AnalyzedPullRequest {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_caliper"));
    repository
        .file(".caliper.toml", "schema_version = 1\n")
        .file("Cargo.toml", "[package]\nname = \"widget\"\n")
        .file("src/lib.rs", "pub fn widget() {}\n")
        .commit("base")
        .checkout_new_branch("feature-a")
        .file("src/a.rs", "pub fn a() {}\n")
        .commit("add a")
        .checkout_new_branch("feature-b")
        .file("src/b.rs", "pub fn b() {}\npub fn b2() {}\n")
        .commit("add b");
    let analysis = repository.caliper(["analyze", "--base", "feature-a", "--review-number", "7"]);
    assert_eq!(analysis.exit_code, 0, "{analysis}");
    let head = repository.rev_parse("HEAD");
    AnalyzedPullRequest { repository, head }
}

fn pull_request(head: &str, base_reference: &str, labels: &[&str]) -> Value {
    json!({
        "body": "Adds b on top of a.",
        "labels": labels.iter().map(|name| json!({ "name": name })).collect::<Vec<_>>(),
        "base": { "ref": base_reference },
        "head": { "sha": head },
        "stack": { "position": 2, "size": 2, "base": { "ref": "main" } },
    })
}

async fn mock_get(server: &MockServer, request_path: &str, body: Value) {
    Mock::given(method("GET"))
        .and(path(request_path))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(server)
        .await;
}

async fn mock_writes(server: &MockServer, status: u16) {
    for write_method in ["POST", "PATCH", "DELETE"] {
        Mock::given(method(write_method))
            .respond_with(ResponseTemplate::new(status).set_body_json(json!({})))
            .mount(server)
            .await;
    }
}

async fn write_requests(server: &MockServer) -> String {
    let requests: Vec<String> = server
        .received_requests()
        .await
        .unwrap_or_default()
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

fn publish(
    AnalyzedPullRequest { repository, head }: &AnalyzedPullRequest,
    server: &MockServer,
    extra_arguments: &[&str],
) -> CaliperOutput {
    let api_url = server.uri();
    let mut arguments = vec![
        "publish",
        "--expected-head",
        head.as_str(),
        "--repository",
        REPOSITORY,
        "--api-url",
        api_url.as_str(),
    ];
    arguments.extend_from_slice(extra_arguments);
    repository.caliper_with_environment(arguments, &[("GITHUB_TOKEN", "test-token")])
}

#[tokio::test(flavor = "multi_thread")]
async fn dry_run_reads_the_pull_request_without_writing() {
    let pull_request_under_test = analyzed_stacked_pull_request();
    let server = MockServer::start().await;
    mock_get(
        &server,
        PULL_REQUEST_PATH,
        pull_request(
            &pull_request_under_test.head,
            "feature-a",
            &["bug", "size/L"],
        ),
    )
    .await;
    mock_get(
        &server,
        REPOSITORY_LABELS_PATH,
        json!([{ "name": "bug" }, { "name": "size/L" }]),
    )
    .await;
    mock_get(&server, COMMENTS_PATH, json!([])).await;
    mock_writes(&server, 500).await;

    let output = publish(&pull_request_under_test, &server, &["--dry-run"]);

    assert_eq!(write_requests(&server).await, "");
    insta::assert_snapshot!(output);
}

#[tokio::test(flavor = "multi_thread")]
async fn creates_labels_and_the_sticky_comment_for_a_stacked_pull_request() {
    let pull_request_under_test = analyzed_stacked_pull_request();
    let server = MockServer::start().await;
    mock_get(
        &server,
        PULL_REQUEST_PATH,
        pull_request(
            &pull_request_under_test.head,
            "feature-a",
            &["bug", "size/L"],
        ),
    )
    .await;
    mock_get(
        &server,
        REPOSITORY_LABELS_PATH,
        json!([{ "name": "bug" }, { "name": "size/L" }]),
    )
    .await;
    mock_get(&server, COMMENTS_PATH, json!([])).await;
    mock_writes(&server, 201).await;

    let output = publish(&pull_request_under_test, &server, &[]);

    assert_eq!(output.exit_code, 0, "{output}");
    insta::assert_snapshot!(write_requests(&server).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn updates_the_bot_comment_and_tolerates_existing_or_missing_labels() {
    let pull_request_under_test = analyzed_stacked_pull_request();
    let server = MockServer::start().await;
    mock_get(
        &server,
        PULL_REQUEST_PATH,
        pull_request(&pull_request_under_test.head, "feature-a", &["size/L"]),
    )
    .await;
    mock_get(
        &server,
        REPOSITORY_LABELS_PATH,
        json!([{ "name": "size/L" }]),
    )
    .await;
    mock_get(
        &server,
        COMMENTS_PATH,
        json!([
            { "id": 11, "body": "<!-- caliper:summary --> pasted by a person", "user": { "type": "User" } },
            { "id": 99, "body": "<!-- caliper:summary -->\n\nOld summary\n", "user": { "type": "Bot" } },
        ]),
    )
    .await;
    Mock::given(method("POST"))
        .and(path(REPOSITORY_LABELS_PATH))
        .respond_with(
            ResponseTemplate::new(422).set_body_json(json!({ "message": "Validation Failed" })),
        )
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .respond_with(
            ResponseTemplate::new(404).set_body_json(json!({ "message": "Label does not exist" })),
        )
        .mount(&server)
        .await;
    mock_writes(&server, 200).await;

    let output = publish(&pull_request_under_test, &server, &[]);

    assert_eq!(output.exit_code, 0, "{output}");
    insta::assert_snapshot!(write_requests(&server).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn skips_stale_analysis_after_the_pull_request_was_retargeted() {
    let pull_request_under_test = analyzed_stacked_pull_request();
    let server = MockServer::start().await;
    mock_get(
        &server,
        PULL_REQUEST_PATH,
        pull_request(&pull_request_under_test.head, "main", &[]),
    )
    .await;
    mock_get(&server, REPOSITORY_LABELS_PATH, json!([])).await;
    mock_get(&server, COMMENTS_PATH, json!([])).await;
    mock_writes(&server, 500).await;

    let output = publish(&pull_request_under_test, &server, &[]);

    assert_eq!(write_requests(&server).await, "");
    insta::assert_snapshot!(output);
}

#[tokio::test(flavor = "multi_thread")]
async fn refuses_an_artifact_produced_for_a_different_head() {
    let pull_request_under_test = analyzed_stacked_pull_request();
    let server = MockServer::start().await;
    let other_head = pull_request_under_test.repository.rev_parse("feature-a");

    let output = pull_request_under_test.repository.caliper_with_environment(
        [
            "publish",
            "--expected-head",
            other_head.as_str(),
            "--repository",
            REPOSITORY,
            "--api-url",
            server.uri().as_str(),
        ],
        &[("GITHUB_TOKEN", "test-token")],
    );

    assert_eq!(
        server.received_requests().await.unwrap_or_default().len(),
        0
    );
    insta::assert_snapshot!(output);
}
