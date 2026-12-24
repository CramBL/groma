use std::path::PathBuf;
use std::{fs, io};

use er::{Er, ErContextExt as _, ErResult, ErTest};
use groma_test_util::{
    GromaOutput, MockComment, MockCommentAuthor, MockGitHub, MockPullRequest, MockStack,
    TestRepository,
};
use indoc::indoc;
use serde_json::{Value, json};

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
    analyzed_stacked_pull_request_with_config("schema_version = 1\n")
}

fn analyzed_stacked_pull_request_with_config(config: &str) -> AnalyzedPullRequest {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(".groma.toml", config)
        .file(
            "Cargo.toml",
            indoc! {r#"
                [package]
                name = "widget"
                "#},
        )
        .file("src/lib.rs", "pub fn widget() {}\n")
        .commit("base")
        .checkout_new_branch("feature-a")
        .file("src/a.rs", "pub fn a() {}\n")
        .commit("add a")
        .checkout_new_branch("feature-b")
        .file(
            "src/b.rs",
            indoc! {r"
                pub fn b() {}
                pub fn b2() {}
                "},
        )
        .commit("add b");
    let analysis = repository.groma(["analyze", "--base", "feature-a", "--review-number", "7"]);
    assert_eq!(analysis.exit_code, 0, "{analysis}");
    let head = repository.rev_parse("HEAD");
    AnalyzedPullRequest { repository, head }
}

fn publish(
    AnalyzedPullRequest { repository, head }: &AnalyzedPullRequest,
    github: &MockGitHub,
    extra_arguments: &[&str],
) -> GromaOutput {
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
    repository.groma_with_environment(arguments, &[("GITHUB_TOKEN", "test-token")])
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
async fn plans_no_crate_labels_when_the_trusted_config_disables_discovery() {
    let pull_request = analyzed_stacked_pull_request();
    pull_request.repository.file(
        ".groma.toml",
        indoc! {r"
            schema_version = 1

            [workspace]
            auto_discover_cargo = false
            "},
    );
    let github = github_with_stacked_pull_request(&pull_request.head, "feature-a", vec![]).await;
    github.repository_labels(&[]).await;
    github.comments(7, &[]).await;

    insta::assert_snapshot!(publish(&pull_request, &github, &["--dry-run"]));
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
                    body: "<!-- groma:summary --> pasted by a person".to_owned(),
                    author: MockCommentAuthor::Person,
                },
                MockComment {
                    id: 99,
                    body: indoc! {r"
                        <!-- groma:summary -->

                        Old summary
                        "}
                    .to_owned(),
                    author: MockCommentAuthor::Bot,
                },
            ],
        )
        .await;
    github
        .respond_to_path(
            "POST",
            "labels",
            422,
            json!({
                "message": "Validation Failed",
                "errors": [{ "resource": "Label", "field": "name", "code": "already_exists" }],
            }),
        )
        .await;
    github
        .respond_to_path(
            "DELETE",
            "issues/7/labels/size%2FL",
            404,
            json!({ "message": "Not Found" }),
        )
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

#[tokio::test(flavor = "multi_thread")]
async fn leaves_an_up_to_date_pull_request_untouched_when_run_again() {
    let pull_request = analyzed_stacked_pull_request();
    let first_run = github_with_stacked_pull_request(&pull_request.head, "feature-a", vec![]).await;
    first_run.repository_labels(&[]).await;
    first_run.comments(7, &[]).await;
    let rendered_comment = publish(
        &pull_request,
        &first_run,
        &["--dry-run", "--format", "json"],
    )
    .json_string("/publish_decision/plan/comment/body");

    let rerun = github_with_stacked_pull_request(
        &pull_request.head,
        "feature-a",
        vec!["crate:widget", "size/XS"],
    )
    .await;
    rerun.repository_labels(&["crate:widget", "size/XS"]).await;
    rerun
        .comments(
            7,
            &[MockComment {
                id: 99,
                body: rendered_comment,
                author: MockCommentAuthor::Bot,
            }],
        )
        .await;
    rerun.respond_to_writes(500).await;

    let output = publish(&pull_request, &rerun, &["--format", "json"]);

    assert_eq!(rerun.write_requests().await, "");
    assert_eq!(
        output.json_string("/publish_decision/plan/comment/action/kind"),
        "no_op"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn skips_missing_tests_when_the_description_contains_the_opt_out_marker() {
    let pull_request = analyzed_stacked_pull_request_with_config(indoc! {r"
        schema_version = 1

        [rules.missing_tests]
        min_prod_lines = 1
        "});
    let planned_labels = |body: &'static str| {
        let pull_request = &pull_request;
        async move {
            let github = MockGitHub::start(REPOSITORY).await;
            let mock_pull_request = MockPullRequest::builder()
                .head(pull_request.head.as_str())
                .base_reference("feature-a")
                .body(body)
                .build();
            github.pull_request(7, &mock_pull_request).await;
            github.repository_labels(&[]).await;
            github.comments(7, &[]).await;
            publish(pull_request, &github, &["--dry-run", "--format", "json"])
                .json_pretty("/publish_decision/plan/labels/to_add")
        }
    };

    let without_marker = planned_labels("Adds b.").await;
    let with_marker = planned_labels("Adds b. [skip-tests]").await;

    assert!(without_marker.contains("needs-tests"), "{without_marker}");
    assert!(!with_marker.contains("needs-tests"), "{with_marker}");
}

#[derive(Er)]
struct RewriteArtifactError {
    path: PathBuf,
    schema_version: u32,
    msg: &'static str,
}

fn rewrite_artifact_schema_version(
    pull_request: &AnalyzedPullRequest,
    schema_version: u32,
) -> ErResult<(), RewriteArtifactError> {
    let path = pull_request.repository.path().join("groma-analysis.json");
    let error_context = |msg| (&path, schema_version, msg);
    let json = fs::read_to_string(&path).er(error_context("read artifact"))?;
    let mut artifact: Value = serde_json::from_str(&json).er(error_context("parse artifact"))?;

    *artifact
        .get_mut("schema_version")
        .er(error_context("missing schema_version"))? = schema_version.into();

    fs::write(&path, artifact.to_string()).er(error_context("write artifact"))
}

/// Renames fields to what they were called before artifact schema version 3.
fn use_fields_of_older_artifacts(pull_request: &AnalyzedPullRequest) -> io::Result<()> {
    let path = pull_request.repository.path().join("groma-analysis.json");
    let artifact = fs::read_to_string(&path)?
        .replace("\"comment\":", "\"comment_or_blank\":")
        .replace("\"kind\": \"package\"", "\"kind\": \"crate\"")
        .replace("\"language\": \"rust\",", "")
        .replace("\"name\":", "\"crate_name\":");
    fs::write(&path, artifact)
}

#[tokio::test(flavor = "multi_thread")]
async fn publishes_artifacts_from_an_older_analyze() -> ErTest {
    let pull_request = analyzed_stacked_pull_request();
    rewrite_artifact_schema_version(&pull_request, 1)?;
    use_fields_of_older_artifacts(&pull_request)?;

    let github = github_with_stacked_pull_request(&pull_request.head, "feature-a", vec![]).await;
    github.repository_labels(&[]).await;
    github.comments(7, &[]).await;
    github.respond_to_writes(500).await;

    let output = publish(&pull_request, &github, &["--dry-run"]);

    assert_eq!(output.exit_code, 0, "{output}");
    assert!(output.stdout.contains("crate:widget"), "{output}");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn rejects_artifacts_from_a_newer_analyze() -> ErTest {
    let pull_request = analyzed_stacked_pull_request();
    rewrite_artifact_schema_version(&pull_request, 4)?;

    let github = github_with_stacked_pull_request(&pull_request.head, "feature-a", vec![]).await;

    let output = publish(&pull_request, &github, &["--dry-run"]);

    assert!(
        output.exit_code != 0
            && output
                .stderr
                .contains("UnsupportedArtifactSchemaVersionError"),
        "{output}"
    );
    Ok(())
}
