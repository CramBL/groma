use groma_test_util::TestRepository;
use indoc::indoc;

fn repository_with_untested_production_change(config: &str) -> TestRepository {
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
        .checkout_new_branch("feature")
        .file(
            "src/lib.rs",
            indoc! {r"
                pub fn widget() {}

                pub fn gadget() -> u32 {
                    let base = 40;
                    base + 2
                }
                "},
        )
        .file("Cargo.lock", "# lock\n")
        .commit("add gadget");
    repository
}

fn rendered_comment(repository: &TestRepository, arguments: &[&str]) -> String {
    repository
        .groma(arguments)
        .json_string("/publish_decision/plan/comment/body")
}

#[test]
fn uses_blockquote_callouts_for_forges_without_alert_syntax() {
    let repository = repository_with_untested_production_change(indoc! {r"
        schema_version = 1

        [rules.missing_tests]
        min_prod_lines = 1
        "});

    insta::assert_snapshot!(rendered_comment(
        &repository,
        &["dry-run", "--format", "json", "--forge-dialect", "gitlab"]
    ));
}

#[test]
fn renders_the_groma_logo_at_the_top_of_the_comment() {
    let repository = repository_with_untested_production_change(indoc! {r"
        schema_version = 1

        [rules.missing_tests]
        min_prod_lines = 1
        "});

    insta::assert_snapshot!(rendered_comment(
        &repository,
        &["dry-run", "--format", "json"]
    ));
}

#[test]
fn omits_the_logo_when_show_logo_is_false() {
    let repository = repository_with_untested_production_change(indoc! {r"
        schema_version = 1

        [publish]
        show_logo = false
        "});

    let comment = rendered_comment(&repository, &["dry-run", "--format", "json"]);

    assert!(!comment.contains("<img"), "logo was rendered: {comment}");
    insta::assert_snapshot!(comment);
}

#[test]
fn keeps_logo_overview_and_warnings_when_trimming_to_the_byte_budget() {
    let repository = repository_with_untested_production_change(indoc! {r"
        schema_version = 1

        [rules.missing_tests]
        min_prod_lines = 1

        [publish]
        max_comment_bytes = 600
        "});

    let comment = rendered_comment(&repository, &["dry-run", "--format", "json"]);

    assert!(comment.len() <= 600, "comment has {} bytes", comment.len());
    assert!(comment.contains("<img src="), "logo was dropped: {comment}");
    insta::assert_snapshot!(comment);
}
