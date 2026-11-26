use caliper_test_util::TestRepository;

#[test]
fn writes_analysis_artifact_for_a_stacked_pull_request() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_caliper"));
    repository
        .file(".caliper.toml", "schema_version = 1\n")
        .file("Cargo.toml", "[package]\nname = \"widget\"\n")
        .file("src/lib.rs", "pub fn widget() {}\n")
        .commit("base")
        .checkout_new_branch("feature-a")
        .file("src/a.rs", "pub fn a() {}\n")
        .commit("add a")
        .checkout_new_branch("feature-b")
        .file("src/b.rs", "/// Docs for b.\npub fn b() {}\n")
        .commit("add b");

    let output = repository.caliper([
        "analyze",
        "--base",
        "feature-a",
        "--review-number",
        "42",
        "--output",
        "out/analysis.json",
    ]);

    insta::assert_snapshot!(output);
    insta::assert_snapshot!(repository.read_normalized_file("out/analysis.json"));
}

#[test]
fn reports_the_requested_range_when_the_base_does_not_exist() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_caliper"));
    repository
        .file(".caliper.toml", "schema_version = 1\n")
        .file("src/lib.rs", "pub fn widget() {}\n")
        .commit("base");

    insta::assert_snapshot!(repository.caliper(["analyze", "--base", "missing-branch"]));
}
