use caliper_test_util::{
    CaliperOutput, MockComment, MockCommentAuthor, MockGitHub, MockPullRequest, MockStack,
    TestRepository,
};

const REPOSITORY: &str = "example/project";
const STACK: MockStack = MockStack {
    position: 2,
    size: 2,
    trunk_reference: "main",
};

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

fn publish(
    AnalyzedPullRequest { repository, head }: &AnalyzedPullRequest,
    github: &MockGitHub,
    extra_arguments: &[&str],
) -> CaliperOutput {
    let api_url = github.api_url();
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

async fn github_with_stacked_pull_request(
    head: &str,
    base_reference: &str,
    labels: Vec<&'static str>,
) -> MockGitHub {
    let github = MockGitHub::start(REPOSITORY).await;
    let pull_request = MockPullRequest::builder()
        .head(head)
        .base_reference(base_reference)
        .labels(labels)
        .stack(STACK)
        .build();
    github.pull_request(7, &pull_request).await;
    github
}

#[tokio::test(flavor = "multi_thread")]
async fn dry_run_reads_the_pull_request_without_writing() {
    let pull_request = analyzed_stacked_pull_request();
    let github =
        github_with_stacked_pull_request(&pull_request.head, "feature-a", vec!["bug", "size/L"])
            .await;
    github.repository_labels(&["bug", "size/L"]).await;
    github.comments(7, &[]).await;
    github.respond_to_writes(500).await;

    let output = publish(&pull_request, &github, &["--dry-run"]);

    assert_eq!(github.write_requests().await, "");
    insta::assert_snapshot!(output);
}

#[tokio::test(flavor = "multi_thread")]
async fn creates_labels_and_the_sticky_comment_for_a_stacked_pull_request() {
    let pull_request = analyzed_stacked_pull_request();
    let github =
        github_with_stacked_pull_request(&pull_request.head, "feature-a", vec!["bug", "size/L"])
            .await;
    github.repository_labels(&["bug", "size/L"]).await;
    github.comments(7, &[]).await;
    github.respond_to_writes(201).await;

    let output = publish(&pull_request, &github, &[]);

    assert_eq!(output.exit_code, 0, "{output}");
    insta::assert_snapshot!(github.write_requests().await);
}

#[tokio::test(flavor = "multi_thread")]
async fn updates_the_bot_comment_and_tolerates_existing_or_missing_labels() {
    let pull_request = analyzed_stacked_pull_request();
    let github =
        github_with_stacked_pull_request(&pull_request.head, "feature-a", vec!["size/L"]).await;
    github.repository_labels(&["size/L"]).await;
    github
        .comments(
            7,
            &[
                MockComment {
                    id: 11,
                    body: "<!-- caliper:summary --> pasted by a person",
                    author: MockCommentAuthor::Person,
                },
                MockComment {
                    id: 99,
                    body: "<!-- caliper:summary -->\n\nOld summary\n",
                    author: MockCommentAuthor::Bot,
                },
            ],
        )
        .await;
    github.respond_to_path("POST", "labels", 422).await;
    github
        .respond_to_path("DELETE", "issues/7/labels/size%2FL", 404)
        .await;
    github.respond_to_writes(200).await;

    let output = publish(&pull_request, &github, &[]);

    assert_eq!(output.exit_code, 0, "{output}");
    insta::assert_snapshot!(github.write_requests().await);
}

#[tokio::test(flavor = "multi_thread")]
async fn skips_stale_analysis_after_the_pull_request_was_retargeted() {
    let pull_request = analyzed_stacked_pull_request();
    let github = github_with_stacked_pull_request(&pull_request.head, "main", vec![]).await;
    github.repository_labels(&[]).await;
    github.comments(7, &[]).await;
    github.respond_to_writes(500).await;

    let output = publish(&pull_request, &github, &[]);

    assert_eq!(github.write_requests().await, "");
    insta::assert_snapshot!(output);
}

#[tokio::test(flavor = "multi_thread")]
async fn refuses_an_artifact_produced_for_a_different_head() {
    let mut pull_request = analyzed_stacked_pull_request();
    let github = MockGitHub::start(REPOSITORY).await;
    pull_request.head = pull_request.repository.rev_parse("feature-a");

    let output = publish(&pull_request, &github, &[]);

    assert_eq!(github.request_count().await, 0);
    insta::assert_snapshot!(output);
}
