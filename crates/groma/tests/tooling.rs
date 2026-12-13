use groma_test_util::TestRepository;
use indoc::indoc;

fn repository(config: &str) -> TestRepository {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(".groma.toml", config)
        .file(
            "Cargo.toml",
            indoc! {r#"
                [workspace]
                members = ["crates/*", "xtask"]
                "#},
        )
        .file(
            "crates/alpha/Cargo.toml",
            indoc! {r#"
                [package]
                name = "alpha"
                "#},
        )
        .file("crates/alpha/src/lib.rs", "pub fn alpha() {}\n")
        .file(
            "xtask/Cargo.toml",
            indoc! {r#"
                [package]
                name = "xtask"
                "#},
        )
        .file("xtask/src/main.rs", "fn main() {}\n")
        .commit("base")
        .checkout_new_branch("feature");
    repository
}

fn script(line_count: usize) -> String {
    let mut lines = vec!["#!/usr/bin/env bash".to_owned()];
    lines.extend((0..line_count).map(|line| format!("echo \"line {line}\"")));
    lines.push(String::new());
    lines.join("\n")
}

/// The parts of a dry run these tests assert on: each file's category, the labels and findings.
fn outcome(repository: &TestRepository) -> Option<String> {
    let output = repository.groma(["dry-run", "--format", "json"]);
    let files: serde_json::Value =
        serde_json::from_str(&output.json_pretty("/report/files")).ok()?;
    let labels: serde_json::Value =
        serde_json::from_str(&output.json_pretty("/evaluation/desired_labels")).ok()?;
    let mut lines = Vec::new();
    for file in files.as_array()? {
        let change = &file["change"];
        let path = change["head_path"]
            .as_str()
            .or_else(|| change["path"].as_str())?;
        let category = file["path_category"].as_str()?;
        let areas: Vec<&str> = file["areas"]
            .as_array()?
            .iter()
            .filter_map(|area| area["crate_name"].as_str())
            .collect();
        lines.push(format!("{path}: {category} {areas:?}"));
    }
    let labels: Vec<&str> = labels
        .as_array()?
        .iter()
        .filter_map(|label| label["name"].as_str())
        .collect();
    lines.push(format!("labels: {labels:?}"));
    lines.push(format!(
        "findings: {}",
        output.json_pretty("/evaluation/findings")
    ));
    Some(lines.join("\n"))
}

#[test]
fn labels_script_only_changes_tooling_only_without_needing_tests() {
    let repository = repository("schema_version = 1\n");
    repository
        .file("scripts/release.sh", script(30))
        .commit("add release script");

    insta::assert_snapshot!(outcome(&repository).expect("a dry run report"), @r#"
    scripts/release.sh: tooling []
    labels: ["size/S", "tooling-only"]
    findings: []
    "#);
}

#[test]
fn reports_tooling_lines_outside_production() {
    let repository = repository("schema_version = 1\n");
    repository
        .file("scripts/release.sh", script(2))
        .commit("add release script");

    let output = repository
        .groma(["dry-run", "--color", "never"])
        .to_string();
    let summary = output
        .lines()
        .find(|line| line.starts_with("Lines changed:"))
        .expect("a line summary");
    insta::assert_snapshot!(summary, @"Lines changed: +0 / -0 prod | +0 / -0 tests | +0 / -0 docs | +0 / -0 ci | +3 / -0 tooling | +0 / -0 comments/blank");
}

#[test]
fn gives_no_composition_label_to_tooling_mixed_with_docs() {
    let repository = repository("schema_version = 1\n");
    repository
        .file("scripts/release.sh", script(2))
        .file("docs/release.md", "# Releasing\n")
        .commit("document the release script");

    insta::assert_snapshot!(outcome(&repository).expect("a dry run report"), @r#"
    docs/release.md: documentation []
    scripts/release.sh: tooling []
    labels: ["size/XS"]
    findings: []
    "#);
}

#[test]
fn keeps_nested_scripts_directories_as_source() {
    let repository = repository("schema_version = 1\n");
    repository
        .file("crates/alpha/src/scripts/mod.rs", "pub fn run() {}\n")
        .commit("add a scripts module");

    insta::assert_snapshot!(outcome(&repository).expect("a dry run report"), @r#"
    crates/alpha/src/scripts/mod.rs: source ["alpha"]
    labels: ["crate:alpha", "size/XS"]
    findings: []
    "#);
}

#[test]
fn attributes_configured_tooling_to_the_crate_it_belongs_to() {
    let repository = repository(indoc! {r#"
        schema_version = 1

        [paths]
        tooling = ["xtask/**"]
        "#});
    repository
        .file(
            "xtask/src/main.rs",
            indoc! {r#"
                fn main() {
                    println!("release");
                }
                "#},
        )
        .file("scripts/release.sh", script(2))
        .commit("extend xtask");

    insta::assert_snapshot!(outcome(&repository).expect("a dry run report"), @r#"
    xtask/src/main.rs: tooling ["xtask"]
    scripts/release.sh: source []
    labels: ["crate:xtask", "size/XS"]
    findings: []
    "#);
}
