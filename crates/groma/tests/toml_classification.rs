use groma_test_util::{DEFAULT_CONFIG, TestRepository, files};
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
fn separates_toml_comments_from_entries() {
    let repository = repository();
    repository
        .file(
            "Cargo.toml",
            indoc! {r#"
                # Package metadata.
                [package]
                name = "demo" # inline comment
                version = "0.1.0"
                description = """
                # not a comment inside multiline string
                still string
                """
            "#},
        )
        .commit("add Cargo.toml");

    let output = repository.dry_run();
    assert_eq!(
        output.text_after("Lines changed: "),
        "+7 / -0 prod | +0 / -0 tests | +0 / -0 docs | +1 / -0 comments | +0 / -0 blank"
    );
    assert!(
        !output.stdout.contains("syntax error"),
        "TOML should parse without notices:\n{output}"
    );
}

#[test]
fn keeps_cargo_and_pyproject_package_ownership_with_toml_comments() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository.file(".groma.toml", DEFAULT_CONFIG);
    files!(repository, {
        "Cargo.toml" => r#"
            [package]
            name = "demo"
            version = "0.1.0"
            "#,
    })
    .commit("base")
    .checkout_new_branch("feature");
    files!(repository, {
        "Cargo.toml" => r#"
            # TODO: remove this comment later
            [package]
            name = "demo"
            version = "0.1.0"
            "#,
    })
    .commit("comment-only Cargo.toml edit");

    let output = repository.dry_run_json();
    let comment = output.comment();
    assert!(
        comment.contains("| `crate:demo` | 0 | 0 | 0 | +1 / -0 |"),
        "{comment}"
    );
    assert!(comment.contains("- Other: +1 / -0 comments"), "{comment}");
}
