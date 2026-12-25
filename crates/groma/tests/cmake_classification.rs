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
fn separates_cmake_line_and_bracket_comments_from_commands() {
    let repository = repository();
    repository
        .file(
            "sdk/c/CMakeLists.txt",
            indoc! {r#"
                # Build the C SDK.
                cmake_minimum_required(VERSION 3.21)
                project(DemoC VERSION 0.1.0 LANGUAGES C) # inline comment
                #[[
                  Bracket comment
                  spanning multiple lines.
                ]]
                set(MSG "
                # not a comment inside quoted argument
                ")
            "#},
        )
        .commit("add CMakeLists.txt");

    let output = repository.dry_run();
    assert_eq!(
        output.text_after("Lines changed: "),
        "+5 / -0 prod | +0 / -0 tests | +0 / -0 docs | +5 / -0 comments | +0 / -0 blank"
    );
    assert!(
        !output.stdout.contains("syntax error"),
        "CMakeLists.txt should parse without notices:\n{output}"
    );
}
