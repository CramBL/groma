#![expect(
    clippy::expect_used,
    reason = "test setup helpers fail the test immediately"
)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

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

fn test_repository(name: &str) -> PathBuf {
    let repository = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if repository.exists() {
        fs::remove_dir_all(&repository).expect("remove previous test repository");
    }
    fs::create_dir_all(repository.join(".git")).expect("create test repository");
    repository
}

fn write_file(repository: &Path, relative_path: &str, content: &str) {
    let path = repository.join(relative_path);
    fs::create_dir_all(path.parent().expect("file has a parent")).expect("create parent directory");
    fs::write(path, content).expect("write file");
}

fn run_caliper(repository: &Path, working_subdirectory: &str, arguments: &[&str]) -> String {
    let working_directory = repository.join(working_subdirectory);
    fs::create_dir_all(&working_directory).expect("create working directory");
    let output = Command::new(env!("CARGO_BIN_EXE_caliper"))
        .args(arguments)
        .current_dir(working_directory)
        .env_remove("CALIPER_CONFIG")
        .env_remove("RUST_LOG")
        .output()
        .expect("run caliper");
    let report = format!(
        "exit code: {}\n--- stdout\n{}--- stderr\n{}",
        output.status.code().expect("caliper exited with a code"),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    report.replace(repository.to_str().expect("UTF-8 path"), "[REPOSITORY]")
}

macro_rules! assert_cli_snapshot {
    ($output:expr) => {
        insta::with_settings!({ filters => vec![(r" @ [\w/.-]+\.rs:\d+:\d+", " @ [source location]")] }, {
            insta::assert_snapshot!($output);
        });
    };
}

#[test]
fn lists_managed_labels_of_spec_example_config_from_repository_subdirectory() {
    let repository = test_repository("spec_example");
    write_file(&repository, ".caliper.toml", SPEC_EXAMPLE_CONFIG);

    assert_cli_snapshot!(run_caliper(
        &repository,
        "crates/some-crate",
        &["validate-config"]
    ));
}

#[test]
fn prefers_github_directory_config_over_root_config() {
    let repository = test_repository("github_directory_preferred");
    write_file(
        &repository,
        ".github/caliper.toml",
        "schema_version = 1\n\n[rules.composition]\nenabled = false\n",
    );
    write_file(&repository, ".caliper.toml", "not valid toml");

    assert_cli_snapshot!(run_caliper(&repository, "", &["validate-config"]));
}

#[test]
fn reports_invalid_value_with_its_location_in_the_config() {
    let repository = test_repository("invalid_color");
    write_file(
        &repository,
        ".caliper.toml",
        "schema_version = 1\n\n[workspace]\ncrate_label_color = \"#1d76db\"\n",
    );

    assert_cli_snapshot!(run_caliper(&repository, "", &["validate-config"]));
}

#[test]
fn reports_searched_paths_when_no_config_is_found() {
    let repository = test_repository("no_config");

    assert_cli_snapshot!(run_caliper(&repository, "", &["validate-config"]));
}
