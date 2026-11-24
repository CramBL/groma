use caliper_test_util::TestRepository;

const CONFIG: &str = r#"schema_version = 1

[paths]
ignore_for_size = ["**/Cargo.lock"]

[rules.missing_tests]
min_prod_lines = 3
"#;

#[test]
fn reports_planned_label_and_comment_actions_for_a_feature_branch() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_caliper"));
    repository
        .file(".caliper.toml", CONFIG)
        .file("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n")
        .file("Cargo.lock", "# lock v1\n")
        .file("crates/chunk-cache/Cargo.toml", "[package]\nname = \"chunk-cache\"\n")
        .file("crates/chunk-cache/src/lib.rs", "pub fn get() {}\n")
        .file("docs/guide.md", "# Guide\n")
        .commit("base")
        .checkout_new_branch("feat/chunk-cache")
        .file(
            "crates/chunk-cache/src/lib.rs",
            "/// Returns the cached chunk.\npub fn get() {}\n\n// Evicts least recently used chunks.\npub fn evict() {\n    let limit = 64;\n    let _ = limit;\n}\n",
        )
        .file("docs/guide.md", "# Guide\n\nThe chunk cache evicts old chunks.\n")
        .file("Cargo.lock", "# lock v2\n")
        .commit("add eviction");

    insta::assert_snapshot!(repository.caliper([
        "dry-run",
        "--existing-label",
        "size/L",
        "--existing-label",
        "bug",
    ]));
}

#[test]
fn reports_base_source_and_stack_position_for_a_stacked_branch() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_caliper"));
    repository
        .file(".caliper.toml", "schema_version = 1\n")
        .file("src/main.rs", "fn main() {}\n")
        .commit("base")
        .checkout_new_branch("feature-a")
        .file("src/a.rs", "pub fn a() {}\n")
        .commit("add a")
        .checkout_new_branch("feature-b")
        .file("src/b.rs", "pub fn b() {}\n")
        .commit("add b")
        .gh_stack_metadata(
            r#"{ "schemaVersion": 1, "repository": "example/project", "stacks": [{ "trunk": { "branch": "main" }, "branches": [{ "branch": "feature-a" }, { "branch": "feature-b" }] }] }"#,
        );

    insta::assert_snapshot!(repository.caliper(["dry-run", "--forge-dialect", "gitlab"]));
}
