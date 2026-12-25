use groma_test_util::{DEFAULT_CONFIG, TestRepository, config, files};
use indoc::indoc;

const CONFIG: &str = config!(
    r#"
    [paths]
    ignore_for_size = ["**/Cargo.lock"]
    "#,
    r#"
    [rules.missing_tests]
    min_prod_lines = 3
    "#
);

#[test]
fn reports_planned_label_and_comment_actions_for_a_feature_branch() {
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
            "crates/chunk-cache/Cargo.toml",
            indoc! {r#"
                [package]
                name = "chunk-cache"
                "#},
        )
        .file("crates/chunk-cache/src/lib.rs", "pub fn get() {}\n")
        .file("docs/guide.md", "# Guide\n")
        .commit("base")
        .checkout_new_branch("feat/chunk-cache");
    files!(
        repository,
        {
            "crates/chunk-cache/src/lib.rs" => r"
                /// Returns the cached chunk.
                pub fn get() {}

                // Evicts least recently used chunks.
                pub fn evict() {
                    let limit = 64;
                    let _ = limit;
                }
                ",
            "docs/guide.md" => r"
                # Guide

                The chunk cache evicts old chunks.
                ",
        }
    )
    .file("Cargo.lock", "# lock v2\n")
    .commit("add eviction");

    insta::assert_snapshot!(repository.groma([
        "dry-run",
        "--existing-label",
        "size/L",
        "--existing-label",
        "bug",
    ]));
}

#[test]
fn reports_base_source_and_stack_position_for_a_stacked_branch() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(".groma.toml", DEFAULT_CONFIG)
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

    insta::assert_snapshot!(repository.groma(["dry-run", "--forge-dialect", "gitlab"]));
}

fn attribution_repository() -> TestRepository {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(".groma.toml", CONFIG)
        .file(
            "Cargo.toml",
            indoc! {r#"
                [package]
                name = "demo"
                version = "0.1.0"
                edition = "2024"
                "#},
        )
        .file("Cargo.lock", "# lock v1\n")
        .file("src/lib.rs", "pub fn a() {}\n")
        .file("benches/bench_a.rs", "fn main() {}\n")
        .file("examples/demo.rs", "fn main() {}\n")
        .file("tests/integration.rs", "#[test]\nfn it_works() {}\n")
        .file("scripts/check.sh", "#!/bin/sh\necho ok\n")
        .commit("base")
        .checkout_new_branch("feat/attribution");
    files!(
        repository,
        {
            "src/lib.rs" => r"
                pub fn a() {}
                pub fn b() -> u32 {
                    1
                }
                ",
            "benches/bench_a.rs" => r"
                fn main() {
                    let _ = 1;
                }
                ",
            "examples/demo.rs" => r#"
                fn main() {
                    println!("demo");
                }
                "#,
            "tests/integration.rs" => r"
                #[test]
                fn it_works() {
                    assert_eq!(1, 1);
                }
                ",
            "scripts/check.sh" => r"
                #!/bin/sh
                echo ok
                echo done
                ",
        }
    )
    .file("Cargo.lock", "# lock v2\n")
    .commit("change across categories");
    repository
}

#[test]
fn explains_attribution_in_tree_and_table_formats() {
    let repository = attribution_repository();

    let tree = repository.groma(["dry-run", "--explain"]).stdout;
    assert!(tree.contains("[Attribution]"), "{tree}");
    assert!(tree.contains("crate:demo"), "{tree}");
    assert!(tree.contains("bench -> other (1 file)"), "{tree}");
    assert!(tree.contains("example -> other (1 file)"), "{tree}");
    assert!(tree.contains("benches/bench_a.rs"), "{tree}");
    assert!(tree.contains("examples/demo.rs"), "{tree}");
    assert!(tree.contains("(unattributed)"), "{tree}");
    assert!(tree.contains("tooling -> other (1 file)"), "{tree}");
    assert!(tree.contains("scripts/check.sh"), "{tree}");
    assert!(tree.contains("excluded from size"), "{tree}");
    assert!(tree.contains("[rust-tree-sitter]"), "{tree}");
    assert!(tree.contains("[bash-tree-sitter]"), "{tree}");
    assert!(
        tree.contains("[fallback-path, excluded from size]"),
        "{tree}"
    );

    let table = repository.groma(["dry-run", "--explain=table"]).stdout;
    assert!(table.contains("[Attribution]"), "{table}");
    assert!(table.contains("File"), "{table}");
    assert!(table.contains("Category"), "{table}");
    assert!(table.contains("Analyzer"), "{table}");
    assert!(table.contains("benches/bench_a.rs"), "{table}");
    assert!(table.contains("examples/demo.rs"), "{table}");
    assert!(table.contains("scripts/check.sh"), "{table}");
}

#[test]
fn area_flag_implies_explain_tree_and_filters_areas() {
    let repository = attribution_repository();

    let filtered = repository.groma(["dry-run", "--area", "crate:demo"]).stdout;
    let attribution = attribution_section(&filtered);
    assert!(attribution.contains("crate:demo"), "{attribution}");
    assert!(
        attribution.contains("bench -> other (1 file)"),
        "{attribution}"
    );
    assert!(!attribution.contains("(unattributed)"), "{attribution}");
    assert!(!attribution.contains("scripts/check.sh"), "{attribution}");

    let filtered_table = repository
        .groma(["dry-run", "--explain=table", "--area", "crate:demo"])
        .stdout;
    let attribution = attribution_section(&filtered_table);
    assert!(attribution.contains("File"), "{attribution}");
    assert!(attribution.contains("crate:demo"), "{attribution}");
    assert!(!attribution.contains("(unattributed)"), "{attribution}");
    assert!(!attribution.contains("scripts/check.sh"), "{attribution}");

    let missing = repository
        .groma(["dry-run", "--area", "crate:nonexistent"])
        .stdout;
    let attribution = attribution_section(&missing);
    assert!(attribution.contains("(no matching areas)"), "{attribution}");
}

fn attribution_section(output: &str) -> &str {
    let Some(start) = output.find("[Attribution]") else {
        panic!("missing [Attribution] section in:\n{output}");
    };
    let end = output[start..]
        .find("[Planned Label Actions]")
        .map_or(output.len(), |offset| start + offset);
    &output[start..end]
}
