use caliper_test_util::TestRepository;

const SPEC_EXAMPLE_CONFIG: &str = r#"schema_version = 1

[workspace]
auto_discover_cargo = true
crate_label_prefix = "crate:"
crate_label_color = "1d76db"

[paths]
ignore_for_size = ["**/Cargo.lock", "**/*.h5", "**/*.mat"]
tests = ["**/tests/**", "**/tests.rs", "crates/test-util*/**"]
docs = ["docs/**", "**/*.md"]
ci = [".github/**", ".gitlab-ci.yml", ".forgejo/**"]
examples = ["examples/**"]
benches = ["benches/**"]

[rust]
test_attributes = ["proptest", "rstest", "tokio::test"]

[rules.size]
enabled = true
thresholds = [
  { label = "size/XS",  max_lines = 25,   color = "009900", description = "Up to 25 code lines" },
  { label = "size/S",   max_lines = 100,  color = "77bb00", description = "26-100 code lines" },
  { label = "size/M",   max_lines = 300,  color = "eebb00", description = "101-300 code lines" },
  { label = "size/L",   max_lines = 600,  color = "ee9900", description = "301-600 code lines" },
  { label = "size/XL",  max_lines = 1200, color = "ee5500", description = "601-1200 code lines" },
  { label = "size/XXL",                   color = "ee0000", description = "Over 1200 code lines" },
]

[rules.composition]
docs_only_label = "docs-only"
tests_only_label = "tests-only"
ci_only_label = "ci-only"

[rules.missing_tests]
enabled = true
min_prod_lines = 15
label = "needs-tests"
opt_out_labels = ["no-tests-needed"]
opt_out_body_markers = ["[skip-tests]"]
severity = "warn" # "warn" | "info"

[publish]
comment_marker = "<!-- caliper:summary -->"
bootstrap_missing_labels = true
max_comment_bytes = 60000
"#;

#[test]
fn lists_managed_labels_of_spec_example_config_from_repository_subdirectory() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_caliper"));
    repository.file(".caliper.toml", SPEC_EXAMPLE_CONFIG);

    insta::assert_snapshot!(repository.caliper_in("crates/some-crate", ["validate-config"]));
}

#[test]
fn prefers_github_directory_config_over_root_config() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_caliper"));
    repository
        .file(
            ".github/caliper.toml",
            "schema_version = 1\n\n[rules.composition]\nenabled = false\n",
        )
        .file(".caliper.toml", "not valid toml");

    insta::assert_snapshot!(repository.caliper(["validate-config"]));
}

#[test]
fn reports_invalid_value_with_its_location_in_the_config() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_caliper"));
    repository.file(
        ".caliper.toml",
        "schema_version = 1\n\n[workspace]\ncrate_label_color = \"#1d76db\"\n",
    );

    insta::assert_snapshot!(repository.caliper(["validate-config"]));
}

#[test]
fn reports_searched_paths_when_no_config_is_found() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_caliper"));

    insta::assert_snapshot!(repository.caliper(["validate-config"]));
}
