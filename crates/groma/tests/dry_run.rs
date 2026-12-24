use groma_test_util::TestRepository;
use indoc::indoc;

const CONFIG: &str = indoc! {r#"
    schema_version = 1

    [paths]
    ignore_for_size = ["**/Cargo.lock", "**/*.h5"]

    [rules.missing_tests]
    min_prod_lines = 2
"#};

fn workspace_repository() -> TestRepository {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(".groma.toml", CONFIG)
        .file(
            "Cargo.toml",
            indoc! {r#"
                [workspace]
                members = ["crates/*"]
                "#},
        )
        .file("Cargo.lock", "# lock v1\n")
        .file(
            "crates/alpha/Cargo.toml",
            indoc! {r#"
                [package]
                name = "alpha"
                "#},
        )
        .file(
            "crates/alpha/src/lib.rs",
            indoc! {r"
                /// Adds one.
                pub fn add_one(value: u32) -> u32 {
                    value + 1
                }

                #[cfg(test)]
                mod tests {
                    #[test]
                    fn adds_one() {
                        assert_eq!(super::add_one(1), 2);
                    }
                }
                "},
        )
        .file(
            "crates/beta/Cargo.toml",
            indoc! {r#"
                [package]
                name = "beta"
                "#},
        )
        .file("crates/beta/src/lib.rs", "pub fn beta() {}\n")
        .file("docs/guide.md", "# Guide\n")
        .commit("base")
        .checkout_new_branch("feature");
    repository
}

#[test]
fn labels_touched_crates_size_and_missing_tests_for_production_changes() {
    let repository = workspace_repository();
    repository
        .file(
            "crates/alpha/src/lib.rs",
            indoc! {r"
                /// Adds one.
                pub fn add_one(value: u32) -> u32 {
                    value + 1
                }

                pub fn add_two(value: u32) -> u32 {
                    add_one(add_one(value))
                }

                #[cfg(test)]
                mod tests {
                    #[test]
                    fn adds_one() {
                        assert_eq!(super::add_one(1), 2);
                    }
                }
                "},
        )
        .rename("crates/beta/src/lib.rs", "crates/beta/src/beta.rs")
        .file(
            "crates/beta/src/lib.rs",
            indoc! {r"
                mod beta;
                pub use beta::beta;
                "},
        )
        .commit("add add_two and split beta");

    insta::assert_snapshot!(repository.groma([
        "dry-run",
        "--format",
        "json",
        "--existing-label",
        "bug"
    ]));
}

#[test]
fn skips_missing_tests_when_pull_request_opts_out() {
    let repository = workspace_repository();
    repository
        .file(
            "crates/beta/src/lib.rs",
            indoc! {r"
                pub fn beta() {}
                pub fn gamma() {}
                pub fn delta() {}
                pub fn epsilon() {}
                "},
        )
        .commit("add functions");

    insta::assert_snapshot!(repository.groma([
        "dry-run",
        "--format",
        "json",
        "--existing-label",
        "no-tests-needed",
        "--pr-body",
        "Refactoring only",
    ]));
}

#[test]
fn labels_docs_only_for_doc_comments_markdown_and_ignored_files() {
    let repository = workspace_repository();
    repository
        .file(
            "crates/alpha/src/lib.rs",
            indoc! {r"
                /// Adds one to the given value.
                ///
                /// Saturates never.
                pub fn add_one(value: u32) -> u32 {
                    value + 1
                }

                #[cfg(test)]
                mod tests {
                    #[test]
                    fn adds_one() {
                        assert_eq!(super::add_one(1), 2);
                    }
                }
                "},
        )
        .file(
            "docs/guide.md",
            indoc! {r"
                # Guide

                How to add one.
                "},
        )
        .file("Cargo.lock", "# lock v2\n")
        .file("fixtures/sample.h5", [0_u8, 1, 2, 3])
        .commit("document add_one");

    insta::assert_snapshot!(repository.groma(["dry-run", "--format", "json"]));
}

#[test]
fn labels_tests_only_for_changes_inside_test_modules() {
    let repository = workspace_repository();
    repository
        .file(
            "crates/alpha/src/lib.rs",
            indoc! {r"
                /// Adds one.
                pub fn add_one(value: u32) -> u32 {
                    value + 1
                }

                #[cfg(test)]
                mod tests {
                    #[test]
                    fn adds_one() {
                        assert_eq!(super::add_one(1), 2);
                    }

                    #[test]
                    fn adds_one_to_zero() {
                        assert_eq!(super::add_one(0), 1);
                    }
                }
                "},
        )
        .commit("test zero");

    insta::assert_snapshot!(repository.groma(["dry-run", "--format", "json"]));
}

#[test]
fn skips_missing_tests_for_ci_only_changes() {
    let repository = workspace_repository();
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

    insta::assert_snapshot!(repository.groma(["dry-run", "--format", "json"]));
}

#[test]
fn skips_missing_tests_for_example_and_bench_changes() {
    let repository = workspace_repository();
    repository
        .file(
            "examples/demo.rs",
            indoc! {r#"
                fn main() {
                    println!("demo");
                }
                "#},
        )
        .file(
            "benches/throughput.rs",
            indoc! {r#"
                fn main() {
                    println!("bench");
                }
                "#},
        )
        .commit("add example and bench");

    insta::assert_snapshot!(repository.groma(["dry-run", "--format", "json"]));
}

#[test]
fn counts_only_source_production_lines_toward_missing_tests() {
    let repository = workspace_repository();
    repository
        .file(
            "crates/beta/src/lib.rs",
            indoc! {r"
                pub fn beta() {}
                pub fn gamma() {}
                pub fn delta() {}
                pub fn epsilon() {}
                pub fn zeta() {}
                "},
        )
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
        .commit("add functions and ci workflow");

    insta::assert_snapshot!(repository.groma(["dry-run", "--format", "json"]));
}

#[test]
fn skips_missing_tests_when_tests_are_added_alongside_production_changes() {
    let repository = workspace_repository();
    repository
        .file(
            "crates/beta/src/lib.rs",
            indoc! {r"
                pub fn beta() {}
                pub fn gamma() {}
                pub fn delta() {}
                pub fn epsilon() {}
                pub fn zeta() {}
                "},
        )
        .file(
            "crates/beta/tests/beta.rs",
            indoc! {r"
                #[test]
                fn beta_runs() {
                    beta::beta();
                }
                "},
        )
        .commit("add functions and integration test");

    insta::assert_snapshot!(repository.groma(["dry-run", "--format", "json"]));
}
