use groma_test_util::TestRepository;
use indoc::{formatdoc, indoc};

const DEFAULT_CONFIG: &str = indoc! {r"
    schema_version = 1
"};
const NO_LABELS: [&str; 0] = [];
const PYTHON_CODE: &str = indoc! {r"
    value = 1
"};
const RUST_CODE: &str = indoc! {r"
    pub fn value() {}
"};

fn repository() -> TestRepository {
    repository_with_config(DEFAULT_CONFIG)
}

fn repository_with_config(config: &str) -> TestRepository {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(".groma.toml", config)
        .commit("base")
        .checkout_new_branch("feature");
    repository
}

fn rust_crate(name: &str) -> String {
    formatdoc! {r#"
        [package]
        name = "{name}"
    "#}
}

fn python_project(name: &str) -> String {
    formatdoc! {r#"
        [project]
        name = "{name}"
    "#}
}

/// The package labels for a change that only adds a file at `path`.
fn package_labels(repository: &TestRepository, path: &str, content: &str) -> Vec<String> {
    repository
        .commit("set up")
        .file(path, content)
        .commit("add a file");
    repository
        .groma(["dry-run", "--format", "json", "--base", "HEAD~1"])
        .package_labels()
}

#[test]
fn labels_nothing_for_loose_scripts_in_a_rust_repository() {
    let repository = repository();
    repository.file("Cargo.toml", rust_crate("engine"));

    assert_eq!(
        package_labels(&repository, "scripts/release.py", PYTHON_CODE),
        NO_LABELS
    );
    assert_eq!(
        package_labels(&repository, "tools/generate.py", PYTHON_CODE),
        NO_LABELS
    );
}

#[test]
fn labels_a_script_project_in_a_rust_repository() {
    let repository = repository();
    repository
        .file("Cargo.toml", rust_crate("engine"))
        .file("scripts/release/pyproject.toml", python_project("release"));

    assert_eq!(
        package_labels(&repository, "scripts/release/main.py", PYTHON_CODE),
        ["py:release"]
    );
}

#[test]
fn labels_a_qa_project_next_to_a_crate() {
    let repository = repository();
    repository
        .file("Cargo.toml", rust_crate("engine"))
        .file("qa/pyproject.toml", python_project("engine-qa"));

    assert_eq!(
        package_labels(&repository, "qa/check_output.py", PYTHON_CODE),
        ["py:engine-qa"]
    );
    assert_eq!(
        package_labels(&repository, "src/lib.rs", RUST_CODE),
        ["crate:engine"]
    );
}

#[test]
fn labels_a_qa_project_among_the_tests_of_a_crate() {
    let repository = repository();
    repository
        .file("Cargo.toml", rust_crate("engine"))
        .file("tests/qa/pyproject.toml", python_project("engine-qa"));

    assert_eq!(
        package_labels(&repository, "tests/qa/check_output.py", PYTHON_CODE),
        ["py:engine-qa"]
    );
    assert_eq!(
        package_labels(&repository, "tests/smoke.rs", RUST_CODE),
        ["crate:engine"]
    );
}

#[test]
fn labels_the_project_for_a_manifest_among_the_tests_of_a_crate() {
    let repository = repository();
    repository.file("Cargo.toml", rust_crate("engine"));

    assert_eq!(
        package_labels(
            &repository,
            "tests/qa/pyproject.toml",
            &python_project("engine-qa")
        ),
        ["py:engine-qa"]
    );
}

#[test]
fn labels_the_crate_for_python_fixtures_and_scripts_among_its_tests() {
    let repository = repository();
    repository.file("Cargo.toml", rust_crate("engine")).file(
        "tests/fixtures/sample/pyproject.toml",
        python_project("sample"),
    );

    assert_eq!(
        package_labels(&repository, "tests/fixtures/sample/main.py", PYTHON_CODE),
        ["crate:engine"]
    );
    assert_eq!(
        package_labels(&repository, "tests/compare.py", PYTHON_CODE),
        ["crate:engine"]
    );
}

#[test]
fn labels_each_side_of_a_maturin_project_separately() {
    let repository = repository();
    repository
        .file("Cargo.toml", rust_crate("shapes"))
        .file("pyproject.toml", python_project("shapes"));

    assert_eq!(
        package_labels(&repository, "src/lib.rs", RUST_CODE),
        ["crate:shapes"]
    );
    assert_eq!(
        package_labels(&repository, "python/shapes/_core.pyi", PYTHON_CODE),
        ["py:shapes"]
    );
    assert_eq!(
        package_labels(&repository, "tests/test_shapes.py", PYTHON_CODE),
        ["py:shapes"]
    );
}

#[test]
fn labels_crates_and_projects_side_by_side_in_a_monorepo() {
    let repository = repository();
    repository
        .file("services/engine/Cargo.toml", rust_crate("engine"))
        .file("services/api/pyproject.toml", python_project("api"));

    assert_eq!(
        package_labels(&repository, "services/engine/src/lib.rs", RUST_CODE),
        ["crate:engine"]
    );
    assert_eq!(
        package_labels(&repository, "services/api/api/main.py", PYTHON_CODE),
        ["py:api"]
    );
    assert_eq!(
        package_labels(&repository, "services/loose/main.py", PYTHON_CODE),
        NO_LABELS
    );
}

#[test]
fn requests_a_label_once_when_the_languages_share_a_prefix() {
    let repository = repository_with_config(indoc! {r#"
        schema_version = 1

        [python]
        package_label_prefix = "crate:"
    "#});
    repository
        .file("Cargo.toml", rust_crate("shapes"))
        .file("pyproject.toml", python_project("shapes"))
        .file("src/lib.rs", RUST_CODE)
        .file("shapes/main.py", PYTHON_CODE)
        .commit("add both sides");

    let labels = repository
        .groma(["dry-run", "--format", "json"])
        .package_labels();

    assert_eq!(labels, ["crate:shapes"]);
}

#[test]
fn counts_each_language_by_its_own_rules() {
    let repository = repository();
    repository
        .file("Cargo.toml", rust_crate("shapes"))
        .file("pyproject.toml", python_project("shapes"))
        .commit("set up")
        .file(
            "src/lib.rs",
            indoc! {r"
                /// Documented.
                pub fn value() {}
            "},
        )
        .file(
            "shapes/main.py",
            indoc! {r"
                # Commented.
                value = 1
            "},
        )
        .file(
            "shapes/test_main.py",
            indoc! {r"
                assert True
            "},
        )
        .commit("change both sides");

    let output = repository.groma(["dry-run", "--color", "never", "--base", "HEAD~1"]);

    assert!(
        output.stdout.contains(
            "+2 / -0 prod | +1 / -0 tests | +1 / -0 docs | +1 / -0 comments | +0 / -0 blank"
        ),
        "{output}"
    );
}
