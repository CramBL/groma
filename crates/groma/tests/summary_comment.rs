use groma_test_util::{TestRepository, config, files};

fn repository_with_untested_production_change(config: &str) -> TestRepository {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository.file(".groma.toml", config);
    files!(repository, {
        "Cargo.toml" => r#"
            [package]
            name = "widget"
            "#,
        "src/lib.rs" => "pub fn widget() {}\n",
    })
    .commit("base")
    .checkout_new_branch("feature");
    files!(repository, {
        "src/lib.rs" => r"
            pub fn widget() {}

            pub fn gadget() -> u32 {
                let base = 40;
                base + 2
            }
            ",
        "Cargo.lock" => "# lock\n",
    })
    .commit("add gadget");
    repository
}

#[test]
fn uses_blockquote_callouts_for_forges_without_alert_syntax() {
    let repository = repository_with_untested_production_change(config!(
        r"
        [rules.missing_tests]
        min_prod_lines = 1
        "
    ));

    insta::assert_snapshot!(
        repository
            .groma(["dry-run", "--format", "json", "--forge-dialect", "gitlab"])
            .comment()
    );
}

#[test]
fn renders_the_groma_icon_at_the_end_of_the_comment() {
    let repository = repository_with_untested_production_change(config!(
        r"
        [rules.missing_tests]
        min_prod_lines = 1
        "
    ));

    insta::assert_snapshot!(repository.dry_run_json().comment());
}

#[test]
fn omits_the_icon_when_show_logo_is_false() {
    let repository = repository_with_untested_production_change(config!(
        r"
        [publish]
        show_logo = false
        "
    ));

    let comment = repository.dry_run_json().comment();

    assert!(!comment.contains("<img"), "icon was rendered: {comment}");
    insta::assert_snapshot!(comment);
}

#[test]
fn keeps_warnings_and_the_icon_when_trimming_to_the_byte_budget() {
    let repository = repository_with_untested_production_change(config!(
        r"
        [rules.missing_tests]
        min_prod_lines = 1
        ",
        r"
        [publish]
        max_comment_bytes = 500
        ",
    ));

    let comment = repository.dry_run_json().comment();

    assert!(comment.len() <= 500, "comment has {} bytes", comment.len());
    assert!(
        comment.contains("Missing tests"),
        "warning was dropped: {comment}"
    );
    assert!(comment.contains("<img src="), "icon was dropped: {comment}");
    insta::assert_snapshot!(comment);
}

#[test]
fn breaks_down_other_sub_buckets_in_how_this_was_counted() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    files!(repository, {
        ".groma.toml" => "schema_version = 1\n",
        "Cargo.toml" => r#"
            [package]
            name = "widget"
            "#,
        "src/lib.rs" => "pub fn widget() {}\n",
        "examples/demo.rs" => "fn main() {}\n",
        "benches/bench_a.rs" => "fn main() {}\n",
        "scripts/check.sh" => "#!/bin/sh\necho ok\n",
    })
    .commit("base")
    .checkout_new_branch("feature");
    files!(repository, {
        "src/lib.rs" => r"
            // A plain comment.
            pub fn widget() {}
            ",
        "examples/demo.rs" => r"
            fn main() {
                let _ = 1;
            }
            ",
        "benches/bench_a.rs" => r"
            fn main() {
                let _ = 2;
            }
            ",
        "scripts/check.sh" => r"
            #!/bin/sh
            echo ok
            echo done
            ",
    })
    .commit("touch other buckets");

    let comment = repository.dry_run_json().comment();
    assert!(
        comment.contains(
            "- Other: +3 / -1 examples, +3 / -1 benches, +1 / -0 tooling, +1 / -0 comments"
        ),
        "expected Other sub-bucket breakdown in comment:\n{comment}"
    );
}
