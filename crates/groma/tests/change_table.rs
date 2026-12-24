use std::fmt::Write as _;

use groma_test_util::TestRepository;
use indoc::{formatdoc, indoc};

/// A repository whose root manifest is a package, so every path sits inside a package directory.
fn root_package_repository(config: &str) -> TestRepository {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(".groma.toml", config)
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

fn rendered_comment(repository: &TestRepository) -> String {
    repository
        .groma(["dry-run", "--format", "json"])
        .json_string("/publish_decision/plan/comment/body")
}

#[test]
fn keeps_repository_level_files_out_of_the_crate_area() {
    let repository = root_package_repository("schema_version = 1\n");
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
        .file(
            "scripts/release.sh",
            indoc! {r"
                #!/usr/bin/env bash
                set -euo pipefail
                cargo publish
                "},
        )
        .file(
            "docs/guide.md",
            indoc! {r"
                # Guide

                How to use the widget.
                "},
        )
        .commit("add repository level files");

    let output = repository.groma(["dry-run", "--format", "json"]);

    assert!(
        !output.stdout.contains("crate:widget"),
        "repository level files were attributed to the crate:\n{output}"
    );
    insta::assert_snapshot!(output);
}

#[test]
fn attributes_manifest_declared_targets_to_their_crate() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(".groma.toml", "schema_version = 1\n")
        .file(
            "Cargo.toml",
            indoc! {r#"
                [package]
                name = "widget"
                build = "custom-build.rs"

                [[bin]]
                name = "widget-fuzz"
                path = "fuzz_targets/parse_file.rs"
                "#},
        )
        .file("src/lib.rs", "pub fn widget() {}\n")
        .file("fuzz_targets/parse_file.rs", "fn main() {}\n")
        .commit("base")
        .checkout_new_branch("feature")
        .file(
            "fuzz_targets/parse_file.rs",
            indoc! {r"
                fn main() {
                    widget();
                }
                "},
        )
        .file("custom-build.rs", "fn main() {}\n")
        .file("fuzz_targets/helper.rs", "pub fn helper() {}\n")
        .commit("change declared targets and add a sibling module");

    insta::assert_snapshot!(repository.groma(["dry-run", "--format", "json"]));
}

#[test]
fn attributes_build_rs_to_a_crate_only_when_cargo_runs_it() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository.file(".groma.toml", "schema_version = 1\n").file(
        "Cargo.toml",
        indoc! {r#"
            [workspace]
            members = ["crates/*"]
            "#},
    );
    for (name, build) in [
        ("implicit", ""),
        ("enabled", "build = true\n"),
        ("disabled", "build = false\n"),
        ("custom", "build = \"./tools/../generate.rs\"\n"),
    ] {
        repository
            .file(
                &format!("crates/{name}/Cargo.toml"),
                formatdoc! {r#"
                    [package]
                    name = "{name}"
                    {build}"#},
            )
            .file(&format!("crates/{name}/src/lib.rs"), "");
    }
    repository.commit("base").checkout_new_branch("feature");
    for name in ["implicit", "enabled", "disabled", "custom"] {
        repository.file(&format!("crates/{name}/build.rs"), "fn main() {}\n");
    }
    repository
        .file("crates/custom/generate.rs", "fn main() {}\n")
        .commit("add build scripts");

    insta::assert_snapshot!(rendered_comment(&repository));
}

#[test]
fn declared_targets_with_relative_segments_are_attributed_to_their_crate() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(".groma.toml", "schema_version = 1\n")
        .file(
            "Cargo.toml",
            indoc! {r#"
                [workspace]
                members = ["crates/*"]
                "#},
        )
        .file(
            "crates/probe/Cargo.toml",
            indoc! {r#"
                [package]
                name = "probe"
                build = "tools/../build/custom.rs"

                [[bin]]
                name = "probe-bin"
                path = "./tools/../bin/main.rs"
                "#},
        )
        .file("crates/probe/src/lib.rs", "")
        .commit("base")
        .checkout_new_branch("feature")
        .file("crates/probe/build/custom.rs", "fn main() {}\n")
        .file("crates/probe/bin/main.rs", "fn main() {}\n")
        .file("crates/probe/build.rs", "fn main() {}\n")
        .commit("add a build script, a bin target and a build.rs cargo does not run");

    insta::assert_snapshot!(rendered_comment(&repository));
}

#[test]
fn attributes_single_table_and_test_targets_to_their_crate() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(".groma.toml", "schema_version = 1\n")
        .file(
            "Cargo.toml",
            indoc! {r#"
                [package]
                name = "widget"
                build = false

                [lib]
                name = "widget"
                path = "./library/widget.rs"

                [[test]]
                name = "smoke"
                path = "harness/smoke.rs"
                "#},
        )
        .file("library/widget.rs", "pub fn widget() {}\n")
        .file("harness/smoke.rs", "#[test] fn smoke() {}\n")
        .commit("base")
        .checkout_new_branch("feature")
        .file(
            "library/widget.rs",
            indoc! {r"
                pub fn widget() {}
                pub fn widget_two() {}
                "},
        )
        .file(
            "harness/smoke.rs",
            indoc! {r"
                #[test] fn smoke() {}
                #[test] fn smoke_two() {}
                "},
        )
        .file("harness/support.rs", "pub fn support() {}\n")
        .commit("change declared lib and test targets, add a sibling module");

    insta::assert_snapshot!(rendered_comment(&repository));
}

#[test]
fn ranks_rows_by_changed_lines_and_folds_the_rest() {
    let repository = root_package_repository("schema_version = 1\n");
    for index in 1..=12 {
        let line_count = 13 - index;
        let mut content = String::new();
        for line in 0..line_count {
            writeln!(content, "echo \"step {index} line {line}\"")
                .expect("writing to a String cannot fail");
        }
        repository.file(&format!("bin/step-{index:02}.sh"), content);
    }
    repository.commit("add twelve scripts");

    insta::assert_snapshot!(rendered_comment(&repository));
}

#[test]
fn folds_crate_and_file_rows_beyond_max_table_rows() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(
            ".groma.toml",
            indoc! {r"
                schema_version = 1

                [publish]
                max_table_rows = 2
                "},
        )
        .file(
            "Cargo.toml",
            indoc! {r#"
                [workspace]
                members = ["crates/*"]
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
            "crates/beta/Cargo.toml",
            indoc! {r#"
                [package]
                name = "beta"
                "#},
        )
        .file("crates/beta/src/lib.rs", "pub fn beta() {}\n")
        .commit("base")
        .checkout_new_branch("feature")
        .file(
            "crates/alpha/src/lib.rs",
            indoc! {r"
                pub fn alpha() {}
                pub fn alpha_two() {}
                pub fn alpha_three() {}
                pub fn alpha_four() {}
                pub fn alpha_five() {}
                "},
        )
        .file(
            "crates/beta/src/lib.rs",
            indoc! {r"
                pub fn beta() {}
                pub fn beta_two() {}
                pub fn beta_three() {}
                pub fn beta_four() {}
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
        .file(
            "scripts/release.sh",
            indoc! {r"
                #!/usr/bin/env bash
                set -euo pipefail
                cargo publish
                "},
        )
        .commit("change two crates and two repository level files");

    insta::assert_snapshot!(rendered_comment(&repository));
}
