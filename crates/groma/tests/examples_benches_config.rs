use groma_test_util::{TestRepository, config, files};

fn repo_with_example_and_bench(groma_config: &str) -> TestRepository {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository.file(".groma.toml", groma_config);
    files!(repository, {
        "Cargo.toml" => r#"
            [package]
            name = "demo"
            version = "0.1.0"
            edition = "2024"
            "#,
        "src/lib.rs" => "pub fn lib() {}\n",
        "examples/basic.rs" => "fn main() {}\n",
        "benches/perf.rs" => "fn main() {}\n",
    })
    .commit("base")
    .checkout_new_branch("feature");
    repository
}

#[test]
fn rolls_examples_and_benches_into_configured_table_columns_while_keeping_analysis_factual() {
    let repository = repo_with_example_and_bench(config!(
        r#"
        [publish.columns]
        examples = "docs"
        benches = "tests"
        "#
    ));
    files!(repository, {
        "examples/basic.rs" => r"
            // comment stays in Other
            fn main() {
                let _ = 1;
            }
            ",
        "benches/perf.rs" => r"
            fn main() {
                let _ = 2;
            }
            ",
    })
    .commit("update example and bench");

    let output = repository.dry_run_json();
    let comment = output.comment();
    assert!(
        comment.contains("| `crate:demo` | 0 | +3 / -1 | +3 / -1 | +1 / -0 |"),
        "{comment}"
    );
    assert!(
        comment.contains("- Other: +1 / -0 comments"),
        "remapped examples/benches should not appear in Other breakdown:\n{comment}"
    );

    let explain = repository.groma(["dry-run", "--explain"]).stdout;
    assert!(explain.contains("example -> docs (1 file)"), "{explain}");
    assert!(explain.contains("bench -> tests (1 file)"), "{explain}");
}

#[test]
fn allows_examples_and_benches_to_satisfy_missing_tests_when_configured() {
    let repository = repo_with_example_and_bench(config!(
        r#"
        [rules.missing_tests]
        min_prod_lines = 1
        satisfied_by = ["tests", "benches"]
        "#
    ));
    files!(repository, {
        "src/lib.rs" => r"
            pub fn lib() {}
            pub fn extra() -> u32 {
                1
            }
            ",
        "benches/perf.rs" => r"
            fn main() {
                let _ = 2;
            }
            ",
    })
    .commit("add prod code and bench");

    let labels = repository.dry_run_json().desired_labels();
    assert!(
        !labels.contains(&"needs-tests".to_owned()),
        "bench should satisfy missing-tests: {labels:?}"
    );
}

#[test]
fn allows_examples_to_participate_in_multiple_composition_labels() {
    let repository = repo_with_example_and_bench(config!(
        r#"
        [rules.composition]
        docs_only_includes = ["examples"]
        tests_only_includes = ["examples", "benches"]
        "#
    ));
    files!(repository, {
        "examples/basic.rs" => r"
            fn main() {
                let _ = 1;
            }
            ",
        "docs/guide.md" => "# Guide\n",
    })
    .commit("example plus doc");

    let labels = repository.dry_run_json().desired_labels();
    assert!(
        labels.contains(&"docs-only".to_owned()),
        "example + docs should get docs-only: {labels:?}"
    );
}

#[test]
fn applies_table_column_rollups_to_non_rust_examples_too() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository.file(
        ".groma.toml",
        config!(
            r#"
            [publish.columns]
            examples = "docs"
            "#
        ),
    );
    files!(repository, {
        "examples/script.py" => "x = 1\n",
    })
    .commit("base")
    .checkout_new_branch("feature");
    files!(repository, {
        "examples/script.py" => r"
            x = 1
            y = 2
            ",
    })
    .commit("update python example");

    let comment = repository.dry_run_json().comment();
    assert!(
        comment.contains("| `examples/script.py` | 0 | 0 | +1 / -0 | 0 |"),
        "{comment}"
    );
}
