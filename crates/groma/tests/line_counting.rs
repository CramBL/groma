use groma_test_util::TestRepository;
use indoc::indoc;

fn root_package_repository() -> TestRepository {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(".groma.toml", "schema_version = 1\n")
        .file(
            "Cargo.toml",
            indoc! {r#"
                [package]
                name = "widget"
                "#},
        )
        .file("src/lib.rs", "pub fn widget() {}\n")
        .commit("base")
        .checkout_new_branch("feature");
    repository
}

#[test]
fn reports_ci_lines_outside_production() {
    let repository = root_package_repository();
    repository
        .file(
            ".github/workflows/ci.yml",
            indoc! {r"
                name: CI
                on: [push]
                jobs:
                  test:
                    runs-on: ubuntu-24.04
                    steps:
                      - run: cargo test
                "},
        )
        .commit("add ci workflow");

    insta::assert_snapshot!(repository.groma(["dry-run"]));
}

#[test]
fn counts_documentation_and_comment_lines_toward_size() {
    let repository = root_package_repository();
    repository
        .file(
            "src/lib.rs",
            indoc! {r"
                /// Adds nothing.
                ///
                /// Kept as an example.
                pub fn widget() {}
                // A trailing note.
                "},
        )
        .commit("document widget");

    insta::assert_snapshot!(repository.groma(["dry-run", "--format", "json"]));
}
