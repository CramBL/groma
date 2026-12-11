use groma_test_util::TestRepository;

const CONFIG: &str = r#"schema_version = 1

[paths]
ignore_for_size = ["**/Cargo.lock", "**/*.h5"]

[rules.missing_tests]
min_prod_lines = 2
"#;

fn workspace_repository() -> TestRepository {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(".groma.toml", CONFIG)
        .file("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n")
        .file("Cargo.lock", "# lock v1\n")
        .file("crates/alpha/Cargo.toml", "[package]\nname = \"alpha\"\n")
        .file(
            "crates/alpha/src/lib.rs",
            "/// Adds one.\npub fn add_one(value: u32) -> u32 {\n    value + 1\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn adds_one() {\n        assert_eq!(super::add_one(1), 2);\n    }\n}\n",
        )
        .file("crates/beta/Cargo.toml", "[package]\nname = \"beta\"\n")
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
            "/// Adds one.\npub fn add_one(value: u32) -> u32 {\n    value + 1\n}\n\npub fn add_two(value: u32) -> u32 {\n    add_one(add_one(value))\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn adds_one() {\n        assert_eq!(super::add_one(1), 2);\n    }\n}\n",
        )
        .rename("crates/beta/src/lib.rs", "crates/beta/src/beta.rs")
        .file("crates/beta/src/lib.rs", "mod beta;\npub use beta::beta;\n")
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
            "pub fn beta() {}\npub fn gamma() {}\npub fn delta() {}\npub fn epsilon() {}\n",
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
            "/// Adds one to the given value.\n///\n/// Saturates never.\npub fn add_one(value: u32) -> u32 {\n    value + 1\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn adds_one() {\n        assert_eq!(super::add_one(1), 2);\n    }\n}\n",
        )
        .file("docs/guide.md", "# Guide\n\nHow to add one.\n")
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
            "/// Adds one.\npub fn add_one(value: u32) -> u32 {\n    value + 1\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn adds_one() {\n        assert_eq!(super::add_one(1), 2);\n    }\n\n    #[test]\n    fn adds_one_to_zero() {\n        assert_eq!(super::add_one(0), 1);\n    }\n}\n",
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
            "name: CI\non: [push]\njobs:\n  test:\n    runs-on: ubuntu-24.04\n    steps:\n      - run: cargo test\n",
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
            "fn main() {\n    println!(\"demo\");\n}\n",
        )
        .file(
            "benches/throughput.rs",
            "fn main() {\n    println!(\"bench\");\n}\n",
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
            "pub fn beta() {}\npub fn gamma() {}\npub fn delta() {}\npub fn epsilon() {}\npub fn zeta() {}\n",
        )
        .file(
            ".github/workflows/ci.yml",
            "name: CI\non: [push]\njobs:\n  test:\n    runs-on: ubuntu-24.04\n    steps:\n      - run: cargo test\n",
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
            "pub fn beta() {}\npub fn gamma() {}\npub fn delta() {}\npub fn epsilon() {}\npub fn zeta() {}\n",
        )
        .file(
            "crates/beta/tests/beta.rs",
            "#[test]\nfn beta_runs() {\n    beta::beta();\n}\n",
        )
        .commit("add functions and integration test");

    insta::assert_snapshot!(repository.groma(["dry-run", "--format", "json"]));
}
