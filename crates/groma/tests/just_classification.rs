use groma_test_util::{DEFAULT_CONFIG, TestRepository, files};

#[test]
fn classifies_justfiles_as_tooling_and_separates_comments() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(".groma.toml", DEFAULT_CONFIG)
        .commit("base")
        .checkout_new_branch("feature");
    files!(repository, {
        "justfile" => r#"
            # Run all checks.
            check:
                #!/usr/bin/env bash
                # Inner shell comment.
                cargo test
            note := """
            # not a comment inside multiline string
            """
        "#,
        "scripts/release.just" => r"
            # Tag a release.
            tag:
                echo tagging
        ",
    })
    .commit("add justfiles");

    let output = repository.dry_run();
    assert_eq!(
        output.text_after("Lines changed: "),
        "+0 / -0 prod | +0 / -0 tests | +0 / -0 docs | +8 / -0 tooling | +3 / -0 comments | +0 / -0 blank"
    );
}
