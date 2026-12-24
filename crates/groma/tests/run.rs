use groma_test_util::{
    DEFAULT_CONFIG, GromaOutput, MockGitHub, MockPullRequest, MockStack, TestRepository,
};
use indoc::indoc;

const REPOSITORY: &str = "example/project";

fn stacked_repository() -> TestRepository {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(".groma.toml", DEFAULT_CONFIG)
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
        .commit("add b")
        .checkout("main");
    repository
}

fn run(repository: &TestRepository, github: &MockGitHub, extra_arguments: &[&str]) -> GromaOutput {
    let api_url = github.api_url();
    let mut arguments = vec![
        "run",
        "--review-number",
        "7",
        "--repository",
        REPOSITORY,
        "--api-url",
        api_url.as_str(),
    ];
    arguments.extend_from_slice(extra_arguments);
    repository.groma_with_environment(arguments, &[("GITHUB_TOKEN", "test-token")])
}

async fn mock_github_with_stacked_pull_request(repository: &TestRepository) -> MockGitHub {
    let github = MockGitHub::start(REPOSITORY).await;
    let pull_request = MockPullRequest::builder()
        .head(repository.rev_parse("feature-b"))
        .base_reference("feature-a")
        .stack(MockStack {
            position: 2,
            size: 2,
            trunk_reference: "main",
        })
        .build();
    github.pull_request(7, &pull_request).await;
    github.repository_labels(&[]).await;
    github.comments(7, &[]).await;
    github
}

#[tokio::test(flavor = "multi_thread")]
async fn measures_the_pull_request_against_its_base_on_the_forge() {
    let repository = stacked_repository();
    let github = mock_github_with_stacked_pull_request(&repository).await;
    github.respond_to_writes(500).await;

    let output = run(&repository, &github, &["--dry-run"]);

    assert_eq!(github.write_requests().await, "");
    insta::assert_snapshot!(output);
}

#[tokio::test(flavor = "multi_thread")]
async fn publishes_labels_and_comment_in_one_step() {
    let repository = stacked_repository();
    let github = mock_github_with_stacked_pull_request(&repository).await;
    github.respond_to_writes(201).await;

    let output = run(&repository, &github, &[]);

    assert_eq!(output.exit_code, 0, "{output}");
    insta::assert_snapshot!(github.write_requests().await);
}
