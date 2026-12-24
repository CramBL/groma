use groma_test_util::{DEFAULT_CONFIG, TestRepository};
use indoc::indoc;

#[test]
fn writes_analysis_artifact_for_a_stacked_pull_request() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(".groma.toml", DEFAULT_CONFIG)
        .file(
            "Cargo.toml",
            indoc! {r#"
                [package]
                name = "widget"
                "#},
        )
        .file("src/lib.rs", "pub fn widget() {}\n")
        .commit("base")
        .checkout_new_branch("feature-a")
        .file("src/a.rs", "pub fn a() {}\n")
        .commit("add a")
        .checkout_new_branch("feature-b")
        .file(
            "src/b.rs",
            indoc! {r"
                /// Docs for b.
                pub fn b() {}
                "},
        )
        .commit("add b");

    let output = repository.groma([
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
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(".groma.toml", DEFAULT_CONFIG)
        .file("src/lib.rs", "pub fn widget() {}\n")
        .commit("base");

    insta::assert_snapshot!(repository.groma(["analyze", "--base", "missing-branch"]));
}
