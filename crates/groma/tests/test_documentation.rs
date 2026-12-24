use groma_test_util::TestRepository;
use indoc::indoc;
use rstest::rstest;

const TEST_PATH: &str = "crates/test-util/src/lib.rs";
const TEST_MODULE: &str = "src/fixtures.rs";

const FIXTURE: &str = "pub fn fixture() {}\n";
const DOCUMENTED_FIXTURE: &str = indoc! {r"
    /// Builds a fixture.
    pub fn fixture() {}
"};
const TWO_FIXTURES: &str = indoc! {r"
    pub fn fixture() {}
    pub fn other_fixture() {}
"};

fn repository() -> TestRepository {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(
            ".groma.toml",
            indoc! {r#"
                schema_version = 1

                [paths]
                tests = ["crates/test-util/**"]
            "#},
        )
        .file(
            "Cargo.toml",
            indoc! {r#"
                [package]
                name = "widget"
            "#},
        )
        .file(
            "src/lib.rs",
            indoc! {r"
                pub fn widget() {}

                #[cfg(test)]
                mod fixtures;

                #[cfg(test)]
                mod tests {
                    fn helper() {}
                }
            "},
        )
        .file(TEST_PATH, FIXTURE)
        .file(TEST_MODULE, FIXTURE)
        .commit("base")
        .checkout_new_branch("feature");
    repository
}

fn lines_changed(repository: &TestRepository) -> String {
    repository
        .groma(["dry-run", "--color", "never"])
        .stdout
        .lines()
        .find(|line| line.starts_with("Lines changed:"))
        .unwrap_or_default()
        .to_owned()
}

fn has_label(repository: &TestRepository, label: &str) -> bool {
    repository
        .groma(["dry-run", "--format", "json"])
        .json_pretty("/evaluation/desired_labels")
        .contains(&format!("\"{label}\""))
}

#[rstest]
fn separates_comments_from_code_in_test_files(#[values(TEST_PATH, TEST_MODULE)] path: &str) {
    let repository = repository();
    repository
        .file(
            path,
            indoc! {r"
                pub fn fixture() {}

                /// Documented.
                // Noted.
                pub fn other_fixture() {}
            "},
        )
        .commit("add a fixture");

    assert_eq!(
        lines_changed(&repository),
        "Lines changed: +0 / -0 prod | +1 / -0 tests | +1 / -0 docs | +1 / -0 comments | +1 / -0 blank"
    );
}

#[test]
fn separates_comments_from_code_in_inline_test_modules() {
    let repository = repository();
    repository
        .file(
            "src/lib.rs",
            indoc! {r"
                pub fn widget() {}

                #[cfg(test)]
                mod fixtures;

                #[cfg(test)]
                mod tests {
                    fn helper() {}

                    /// Documented.
                    // Noted.
                    fn other_helper() {}
                }
            "},
        )
        .commit("add a test helper");

    assert_eq!(
        lines_changed(&repository),
        "Lines changed: +0 / -0 prod | +1 / -0 tests | +1 / -0 docs | +1 / -0 comments | +1 / -0 blank"
    );
    assert!(has_label(&repository, "tests-only"));
}

#[rstest]
fn labels_documented_test_files_tests_only(#[values(TEST_PATH, TEST_MODULE)] path: &str) {
    let repository = repository();
    repository
        .file(path, DOCUMENTED_FIXTURE)
        .commit("document the fixture");

    assert!(has_label(&repository, "tests-only"));
}

#[test]
fn labels_documented_inline_test_modules_tests_only() {
    let repository = repository();
    repository
        .file(
            "src/lib.rs",
            indoc! {r"
                pub fn widget() {}

                #[cfg(test)]
                mod fixtures;

                /// Tests the widget.
                #[cfg(test)]
                mod tests {
                    /// Helps the tests.
                    fn helper() {}
                }
            "},
        )
        .commit("document the tests");

    assert!(has_label(&repository, "tests-only"));
}

#[test]
fn labels_test_documentation_before_test_code_tests_only() {
    let repository = repository();
    repository
        .file(TEST_PATH, DOCUMENTED_FIXTURE)
        .file(TEST_MODULE, TWO_FIXTURES)
        .commit("document one fixture and add another");

    assert!(has_label(&repository, "tests-only"));
}

#[test]
fn labels_test_documentation_after_test_code_tests_only() {
    let repository = repository();
    repository
        .file(TEST_PATH, TWO_FIXTURES)
        .file(TEST_MODULE, DOCUMENTED_FIXTURE)
        .commit("add a fixture and document another");

    assert!(has_label(&repository, "tests-only"));
}

#[rstest]
fn labels_test_documentation_next_to_other_documentation_docs_only(
    #[values(TEST_PATH, TEST_MODULE)] path: &str,
) {
    let repository = repository();
    repository
        .file(path, DOCUMENTED_FIXTURE)
        .file("docs/guide.md", "# Guide\n")
        .commit("document the fixture and add a guide");

    assert!(has_label(&repository, "docs-only"));
}

#[test]
fn gives_no_composition_label_to_test_code_next_to_other_documentation() {
    let repository = repository();
    repository
        .file(TEST_PATH, TWO_FIXTURES)
        .file("docs/guide.md", "# Guide\n")
        .commit("add a fixture and a guide");

    assert!(!has_label(&repository, "tests-only"));
    assert!(!has_label(&repository, "docs-only"));
}

#[test]
fn needs_tests_when_test_files_only_gain_documentation() {
    let repository = repository();
    repository
        .file("src/production.rs", "pub fn produced() {}\n".repeat(40))
        .file(TEST_PATH, DOCUMENTED_FIXTURE)
        .commit("add production code and document the fixture");

    assert!(has_label(&repository, "needs-tests"));
}
