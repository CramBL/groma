use er::{Er, ErContextExt as _, ErResult, ErSaveExt as _, ErTest, er_bail};
use groma_test_util::{DEFAULT_CONFIG, GromaOutput, TestRepository, config, files};
use indoc::indoc;
use serde_json::Value;

fn repository(config: &str) -> TestRepository {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository.file(".groma.toml", config);
    files!(repository, {
        "Cargo.toml" => r#"
            [workspace]
            members = ["crates/*", "xtask"]
            "#,
        "crates/alpha/Cargo.toml" => r#"
            [package]
            name = "alpha"
            "#,
        "crates/alpha/src/lib.rs" => "pub fn alpha() {}\n",
        "xtask/Cargo.toml" => r#"
            [package]
            name = "xtask"
            "#,
        "xtask/src/main.rs" => "fn main() {}\n",
    })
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

#[derive(Er)]
struct DryRunError {
    exit_code: i32,
}

fn dry_run_stdout(
    GromaOutput {
        exit_code,
        stdout,
        stderr,
    }: GromaOutput,
) -> ErResult<String, DryRunError> {
    if exit_code != 0 {
        er_bail!(DryRunError::new(exit_code).er_save("groma stderr", stderr));
    }

    Ok(stdout)
}

#[derive(Er)]
struct ReadOutcomeError {
    msg: &'static str,
}

/// The parts of a dry run these tests assert on: each file's category, the labels and findings.
fn outcome(repository: &TestRepository) -> ErResult<String, ReadOutcomeError> {
    let output = repository.dry_run_json();
    let stdout = dry_run_stdout(output).er("run groma dry-run")?;

    let json: Value = serde_json::from_str(&stdout).er("parse dry-run output")?;
    let files = json
        .pointer("/report/files")
        .and_then(Value::as_array)
        .er("read report.files")?;
    let mut lines = Vec::new();
    for file in files {
        let change = &file["change"];
        let path = change["head_path"]
            .as_str()
            .or_else(|| change["path"].as_str())
            .or_else(|| change["base_path"].as_str())
            .er("read changed file path")?;
        let category = file["path_category"].as_str().er("read path_category")?;

        let mut areas = Vec::new();
        for area in file["areas"].as_array().er("read file areas")? {
            areas.push(area["name"].as_str().er("read area name")?);
        }
        lines.push(format!("{path}: {category} {areas:?}"));
    }

    let desired_labels = json
        .pointer("/evaluation/desired_labels")
        .and_then(Value::as_array)
        .er("read evaluation.desired_labels")?;
    let mut labels = Vec::new();
    for label in desired_labels {
        labels.push(label["name"].as_str().er("read label name")?);
    }
    lines.push(format!("labels: {labels:?}"));

    let findings = json
        .pointer("/evaluation/findings")
        .and_then(Value::as_array)
        .er("read evaluation.findings")?;
    let findings = serde_json::to_string_pretty(findings).er("format findings")?;
    lines.push(format!("findings: {findings}"));
    Ok(lines.join("\n"))
}

#[derive(Er)]
enum ReadLinesChangedError {
    Command,
    MissingSummary,
}

fn lines_changed(repository: &TestRepository) -> ErResult<String, ReadLinesChangedError> {
    let output = repository.dry_run();
    let stdout = dry_run_stdout(output).er(ReadLinesChangedError::command)?;

    stdout
        .lines()
        .find(|line| line.starts_with("Lines changed:"))
        .map(str::to_owned)
        .er(ReadLinesChangedError::missing_summary)
}

#[test]
fn labels_script_only_changes_tooling_only_without_needing_tests() -> ErTest {
    let repository = repository(DEFAULT_CONFIG);
    repository
        .file("scripts/release.sh", script(30))
        .commit("add release script");

    insta::assert_snapshot!(outcome(&repository)?, @r#"
    scripts/release.sh: tooling []
    labels: ["size/S", "tooling-only"]
    findings: []
    "#);
    Ok(())
}

#[test]
fn reports_tooling_lines_outside_production() -> ErTest {
    let repository = repository(DEFAULT_CONFIG);
    repository
        .file("scripts/release.sh", script(2))
        .commit("add release script");

    insta::assert_snapshot!(lines_changed(&repository)?, @"Lines changed: +0 / -0 prod | +0 / -0 tests | +0 / -0 docs | +3 / -0 tooling | +0 / -0 comments | +0 / -0 blank");
    Ok(())
}

#[test]
fn gives_no_composition_label_to_tooling_mixed_with_docs() -> ErTest {
    let repository = repository(DEFAULT_CONFIG);
    repository
        .file("scripts/release.sh", script(2))
        .file("docs/release.md", "# Releasing\n")
        .commit("document the release script");

    insta::assert_snapshot!(outcome(&repository)?, @r#"
    docs/release.md: documentation []
    scripts/release.sh: tooling []
    labels: ["size/XS"]
    findings: []
    "#);
    Ok(())
}

#[test]
fn keeps_nested_scripts_directories_as_source() -> ErTest {
    let repository = repository(DEFAULT_CONFIG);
    repository
        .file("crates/alpha/src/scripts/mod.rs", "pub fn run() {}\n")
        .commit("add a scripts module");

    insta::assert_snapshot!(outcome(&repository)?, @r#"
    crates/alpha/src/scripts/mod.rs: source ["alpha"]
    labels: ["crate:alpha", "size/XS"]
    findings: []
    "#);
    Ok(())
}

#[test]
fn attributes_configured_tooling_to_the_crate_it_belongs_to() -> ErTest {
    let repository = repository(config!(
        r#"
        [paths]
        tooling = ["xtask/**"]
        "#
    ));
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

    insta::assert_snapshot!(outcome(&repository)?, @r#"
    xtask/src/main.rs: tooling ["xtask"]
    scripts/release.sh: source []
    labels: ["crate:xtask", "size/XS"]
    findings: []
    "#);
    Ok(())
}

fn rust_lines(line_count: usize) -> String {
    let mut lines: Vec<String> = (0..line_count)
        .map(|index| format!("fn step_{index}() {{}}"))
        .collect();
    lines.push(String::new());
    lines.join("\n")
}

#[test]
fn classifies_a_crates_own_examples_and_benches_without_needing_tests() -> ErTest {
    let repository = repository(DEFAULT_CONFIG);
    repository
        .file("crates/alpha/examples/demo.rs", rust_lines(20))
        .file("crates/alpha/benches/throughput.rs", rust_lines(20))
        .commit("add an example and a bench");

    insta::assert_snapshot!(outcome(&repository)?, @r#"
    crates/alpha/benches/throughput.rs: bench ["alpha"]
    crates/alpha/examples/demo.rs: example ["alpha"]
    labels: ["crate:alpha", "size/S"]
    findings: []
    "#);
    Ok(())
}

#[test]
fn reports_example_and_bench_lines_outside_production() -> ErTest {
    let repository = repository(DEFAULT_CONFIG);
    repository
        .file("crates/alpha/examples/demo.rs", rust_lines(2))
        .file("crates/alpha/benches/throughput.rs", rust_lines(3))
        .commit("add an example and a bench");

    insta::assert_snapshot!(lines_changed(&repository)?, @"Lines changed: +0 / -0 prod | +0 / -0 tests | +0 / -0 docs | +2 / -0 examples | +3 / -0 benches | +0 / -0 comments | +0 / -0 blank");
    Ok(())
}

#[test]
fn keeps_an_examples_module_as_source() -> ErTest {
    let repository = repository(DEFAULT_CONFIG);
    repository
        .file("crates/alpha/src/examples/mod.rs", "pub fn run() {}\n")
        .commit("add an examples module");

    insta::assert_snapshot!(outcome(&repository)?, @r#"
    crates/alpha/src/examples/mod.rs: source ["alpha"]
    labels: ["crate:alpha", "size/XS"]
    findings: []
    "#);
    Ok(())
}

#[test]
fn classifies_declared_example_and_bench_targets_wherever_they_live() -> ErTest {
    let repository = repository(DEFAULT_CONFIG);
    files!(repository, {
        "crates/alpha/Cargo.toml" => r#"
            [package]
            name = "alpha"

            [[example]]
            name = "demo"
            path = "demos/demo.rs"

            [[bench]]
            name = "throughput"
            path = "perf/throughput.rs"
            "#,
        "crates/alpha/demos/demo.rs" => "fn main() {}\n",
        "crates/alpha/perf/throughput.rs" => "fn main() {}\n",
    })
    .commit("declare an example and a bench");

    insta::assert_snapshot!(outcome(&repository)?, @r#"
    crates/alpha/Cargo.toml: source ["alpha"]
    crates/alpha/demos/demo.rs: example ["alpha"]
    crates/alpha/perf/throughput.rs: bench ["alpha"]
    labels: ["crate:alpha", "size/XS"]
    findings: []
    "#);
    Ok(())
}

#[test]
fn classifies_insta_snapshots_and_integration_tests_as_tests_by_default() -> ErTest {
    let repository = repository(DEFAULT_CONFIG);
    files!(repository, {
        "crates/alpha/src/snapshots/alpha__test.snap" => "snapshot content\n",
        "sdk/integration-tests/smoke.c" => "int main(void) { return 0; }\n",
    })
    .commit("add snapshot and integration test");

    insta::assert_snapshot!(outcome(&repository)?, @r#"
    crates/alpha/src/snapshots/alpha__test.snap: test ["alpha"]
    sdk/integration-tests/smoke.c: test []
    labels: ["crate:alpha", "size/XS", "tests-only"]
    findings: []
    "#);
    Ok(())
}
