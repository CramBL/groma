use groma_test_util::TestRepository;
use indoc::indoc;
use rstest::rstest;

const DEFAULT_CONFIG: &str = indoc! {r"
    schema_version = 1
"};
const CODE: &str = indoc! {r"
    value = 1
"};

fn repository(config: &str) -> TestRepository {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(".groma.toml", config)
        .commit("base")
        .checkout_new_branch("feature");
    repository
}

fn repository_with_pyproject(pyproject: &str) -> TestRepository {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(".groma.toml", DEFAULT_CONFIG)
        .file("pyproject.toml", pyproject)
        .commit("base")
        .checkout_new_branch("feature");
    repository
}

/// Whether a file added at `path` counts as test code.
fn is_test(repository: &TestRepository, path: &str) -> bool {
    repository.file(path, CODE).commit("add a file");
    repository
        .groma(["dry-run", "--color", "never", "--base", "HEAD~1"])
        .stdout
        .contains("| +1 / -0 tests |")
}

#[rstest]
fn recognizes_conventional_names(
    #[values(
        "test_shapes.py",
        "src/shapes/shapes_test.py",
        "conftest.py",
        "shop/tests.py"
    )]
    path: &str,
) {
    assert!(is_test(&repository(DEFAULT_CONFIG), path));
}

#[rstest]
fn leaves_other_names_alone(
    #[values("shapes.py", "testing.py", "contest.py", "latest_shapes.py")] path: &str,
) {
    assert!(!is_test(&repository(DEFAULT_CONFIG), path));
}

#[test]
fn recognizes_conventional_names_next_to_custom_test_paths() {
    let repository = repository(indoc! {r#"
        schema_version = 1

        [paths]
        tests = ["checks/**"]
    "#});

    assert!(is_test(&repository, "test_shapes.py"));
}

#[test]
fn only_uses_the_configured_paths_when_detection_is_off() {
    let repository = repository(indoc! {r"
        schema_version = 1

        [python]
        detect_tests = false
    "});

    assert!(!is_test(&repository, "test_shapes.py"));
    assert!(is_test(&repository, "tests/helpers.py"));
}

#[test]
fn recognizes_helpers_in_listed_test_paths() {
    let repository = repository_with_pyproject(indoc! {r#"
        [tool.pytest]
        testpaths = ["./checks/"]
    "#});

    assert!(is_test(&repository, "checks/helpers.py"));
    assert!(!is_test(&repository, "shapes/helpers.py"));
}

#[test]
fn recognizes_helpers_in_ini_style_test_paths() {
    let repository = repository_with_pyproject(indoc! {r#"
        [tool.pytest.ini_options]
        testpaths = ["checks"]
    "#});

    assert!(is_test(&repository, "checks/helpers.py"));
    assert!(!is_test(&repository, "shapes/helpers.py"));
}

#[test]
fn recognizes_helpers_in_space_separated_test_paths() {
    let repository = repository_with_pyproject(indoc! {r#"
        [tool.pytest.ini_options]
        testpaths = "other checks"
    "#});

    assert!(is_test(&repository, "checks/helpers.py"));
    assert!(!is_test(&repository, "shapes/helpers.py"));
}

#[test]
fn recognizes_helpers_in_test_paths_with_a_glob() {
    let repository = repository_with_pyproject(indoc! {r#"
        [tool.pytest]
        testpaths = ["check*"]
    "#});

    assert!(is_test(&repository, "checks/helpers.py"));
    assert!(!is_test(&repository, "shapes/helpers.py"));
}

#[test]
fn prefers_pytest_toml_over_pyproject() {
    let repository = repository_with_pyproject(indoc! {r#"
        [tool.pytest]
        testpaths = ["checks"]
    "#});
    repository.file(
        "pytest.toml",
        indoc! {r#"
            [pytest]
            testpaths = ["specs"]
        "#},
    );

    assert!(is_test(&repository, "specs/helpers.py"));
    assert!(!is_test(&repository, "checks/helpers.py"));
}

#[test]
fn keeps_a_package_in_the_test_paths_as_production() {
    let repository = repository_with_pyproject(indoc! {r#"
        [tool.pytest]
        testpaths = ["shapes"]
    "#});
    repository.file("shapes/__init__.py", "");

    assert!(!is_test(&repository, "shapes/square.py"));
    assert!(!is_test(&repository, "shapes/round/circle.py"));
    assert!(is_test(&repository, "shapes/test_square.py"));
}

#[test]
fn keeps_source_directories_in_the_test_paths_as_production() {
    let repository = repository_with_pyproject(indoc! {r#"
        [tool.pytest]
        testpaths = [".", "src"]
    "#});

    assert!(!is_test(&repository, "src/shapes/square.py"));
    assert!(!is_test(&repository, "square.py"));
}

#[test]
fn keeps_the_uv_module_root_in_the_test_paths_as_production() {
    let repository = repository_with_pyproject(indoc! {r#"
        [tool.pytest]
        testpaths = ["lib"]

        [tool.uv.build-backend]
        module-root = "lib"
    "#});

    assert!(!is_test(&repository, "lib/shapes/square.py"));
}

#[test]
fn keeps_workspace_members_in_the_test_paths_as_production() {
    let repository = repository_with_pyproject(indoc! {r#"
        [tool.pytest]
        testpaths = ["packages"]
    "#});
    repository.file(
        "packages/shapes/pyproject.toml",
        indoc! {r#"
            [project]
            name = "shapes"
        "#},
    );

    assert!(!is_test(
        &repository,
        "packages/shapes/src/shapes/square.py"
    ));
}

#[test]
fn recognizes_test_packages_in_the_test_paths() {
    let repository = repository_with_pyproject(indoc! {r#"
        [tool.pytest]
        testpaths = ["unit_tests"]
    "#});
    repository.file("unit_tests/__init__.py", "");

    assert!(is_test(&repository, "unit_tests/helpers.py"));
}

#[test]
fn applies_custom_file_patterns_inside_the_test_paths() {
    let repository = repository_with_pyproject(indoc! {r#"
        [tool.pytest]
        testpaths = ["shapes"]
        python_files = ["check_*.py"]
    "#});
    repository.file("shapes/__init__.py", "");

    assert!(is_test(&repository, "shapes/check_square.py"));
    assert!(!is_test(&repository, "tools/check_square.py"));
}

#[test]
fn ignores_file_patterns_that_match_every_module() {
    let repository = repository_with_pyproject(indoc! {r#"
        [tool.pytest]
        python_files = ["*.py"]
    "#});

    assert!(!is_test(&repository, "square.py"));
}

#[test]
fn inherits_the_configuration_of_the_workspace_root() {
    let repository = repository_with_pyproject(indoc! {r#"
        [tool.pytest]
        python_files = ["check_*.py"]
    "#});
    repository.file(
        "packages/shapes/pyproject.toml",
        indoc! {r#"
            [project]
            name = "shapes"
        "#},
    );

    assert!(is_test(&repository, "packages/shapes/check_square.py"));
}

#[test]
fn ignores_an_unreadable_configuration() {
    let repository = repository_with_pyproject("not toml");

    assert!(!is_test(&repository, "shapes.py"));
    assert!(is_test(&repository, "test_shapes.py"));
}
