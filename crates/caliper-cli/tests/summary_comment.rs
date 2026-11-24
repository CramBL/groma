use caliper_test_util::TestRepository;

fn repository_with_untested_production_change(config: &str) -> TestRepository {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_caliper"));
    repository
        .file(".caliper.toml", config)
        .file("Cargo.toml", "[package]\nname = \"widget\"\n")
        .file("src/lib.rs", "pub fn widget() {}\n")
        .commit("base")
        .checkout_new_branch("feature")
        .file(
            "src/lib.rs",
            "pub fn widget() {}\n\npub fn gadget() -> u32 {\n    let base = 40;\n    base + 2\n}\n",
        )
        .file("Cargo.lock", "# lock\n")
        .commit("add gadget");
    repository
}

fn rendered_comment(repository: &TestRepository, arguments: &[&str]) -> String {
    repository
        .caliper(arguments)
        .json_string("/publish_decision/plan/comment/body")
}

#[test]
fn uses_blockquote_callouts_for_forges_without_alert_syntax() {
    let repository = repository_with_untested_production_change(
        "schema_version = 1\n\n[rules.missing_tests]\nmin_prod_lines = 1\n",
    );

    insta::assert_snapshot!(rendered_comment(
        &repository,
        &["dry-run", "--format", "json", "--forge-dialect", "gitlab"]
    ));
}

#[test]
fn keeps_overview_and_warnings_when_trimming_to_the_byte_budget() {
    let repository = repository_with_untested_production_change(
        "schema_version = 1\n\n[rules.missing_tests]\nmin_prod_lines = 1\n\n[publish]\nmax_comment_bytes = 400\n",
    );

    let comment = rendered_comment(&repository, &["dry-run", "--format", "json"]);

    assert!(comment.len() <= 400, "comment has {} bytes", comment.len());
    insta::assert_snapshot!(comment);
}
