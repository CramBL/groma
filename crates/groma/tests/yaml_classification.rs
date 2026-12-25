use groma_test_util::{DEFAULT_CONFIG, TestRepository};
use indoc::indoc;

fn repository() -> TestRepository {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(".groma.toml", DEFAULT_CONFIG)
        .commit("base")
        .checkout_new_branch("feature");
    repository
}

#[test]
fn separates_yaml_comments_from_entries() {
    let repository = repository();
    repository
        .file(
            "config/app.yaml",
            indoc! {r#"
                # Application settings.
                service:
                  name: demo # inline comment
                  script: |
                    # not a comment inside block scalar
                    echo "hello"
                  # Another comment.
                  retries: 3
            "#},
        )
        .commit("add app.yaml");

    let output = repository.dry_run();
    assert_eq!(
        output.text_after("Lines changed: "),
        "+6 / -0 prod | +0 / -0 tests | +0 / -0 docs | +2 / -0 comments | +0 / -0 blank"
    );
    assert!(
        !output.stdout.contains("syntax error"),
        "YAML should parse without notices:\n{output}"
    );
}

#[test]
fn separates_yaml_comments_from_ci_workflow_lines() {
    let repository = repository();
    repository
        .file(
            ".github/workflows/ci.yml",
            indoc! {r"
                # Run tests on push.
                name: CI
                on: push
                jobs:
                  test:
                    runs-on: ubuntu-latest
                    steps:
                      # Run cargo test.
                      - run: cargo test
            "},
        )
        .commit("add ci.yml");

    let output = repository.dry_run();
    assert_eq!(
        output.text_after("Lines changed: "),
        "+0 / -0 prod | +0 / -0 tests | +0 / -0 docs | +7 / -0 ci | +2 / -0 comments | +0 / -0 blank"
    );
}
