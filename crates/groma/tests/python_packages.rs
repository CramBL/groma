use groma_test_util::TestRepository;
use indoc::indoc;

const DEFAULT_CONFIG: &str = indoc! {r"
    schema_version = 1
"};
const NO_LABELS: [&str; 0] = [];
const CODE: &str = indoc! {r"
    value = 1
"};
const SHAPES: &str = indoc! {r#"
    [project]
    name = "shapes"
"#};
const ROOT: &str = indoc! {r#"
    [project]
    name = "root"
"#};
const WORKSPACE: &str = indoc! {r#"
    [project]
    name = "root"

    [tool.uv.workspace]
    members = ["packages/*"]
    exclude = ["packages/legacy"]
"#};

fn repository(pyproject: &str) -> TestRepository {
    repository_with_config(DEFAULT_CONFIG, pyproject)
}

fn repository_with_config(config: &str, pyproject: &str) -> TestRepository {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(".groma.toml", config)
        .file("pyproject.toml", pyproject)
        .commit("base")
        .checkout_new_branch("feature");
    repository
}

/// The package labels for a change that only adds a file at `path`.
fn package_labels(repository: &TestRepository, path: &str) -> Vec<String> {
    repository
        .commit("set up")
        .file(path, CODE)
        .commit("add a file");
    repository
        .groma(["dry-run", "--format", "json", "--base", "HEAD~1"])
        .package_labels()
}

#[test]
fn labels_the_project_a_file_belongs_to() {
    let repository = repository(SHAPES);

    assert_eq!(
        package_labels(&repository, "src/shapes/square.py"),
        ["py:shapes"]
    );
}

#[test]
fn normalizes_the_project_name() {
    let repository = repository(indoc! {r#"
        [project]
        name = "My_Shapes.Core"
    "#});

    assert_eq!(
        package_labels(&repository, "square.py"),
        ["py:my-shapes-core"]
    );
}

#[test]
fn labels_nothing_without_a_project_name() {
    let repository = repository(indoc! {r"
        [tool.ruff]
        line-length = 100
    "});

    assert_eq!(package_labels(&repository, "square.py"), NO_LABELS);
}

#[test]
fn labels_nothing_for_files_that_are_not_python() {
    let repository = repository(SHAPES);

    assert_eq!(package_labels(&repository, "data/square.json"), NO_LABELS);
}

#[test]
fn labels_nothing_when_discovery_is_off() {
    let config = indoc! {r"
        schema_version = 1

        [python]
        discover_packages = false
    "};
    let repository = repository_with_config(config, SHAPES);

    assert_eq!(package_labels(&repository, "square.py"), NO_LABELS);
}

#[test]
fn labels_a_workspace_member() {
    let repository = repository(WORKSPACE);
    repository.file("packages/shapes/pyproject.toml", SHAPES);

    assert_eq!(
        package_labels(&repository, "packages/shapes/square.py"),
        ["py:shapes"]
    );
}

#[test]
fn labels_a_project_that_the_workspace_excludes() {
    let repository = repository(WORKSPACE);
    repository.file(
        "packages/legacy/pyproject.toml",
        indoc! {r#"
            [project]
            name = "legacy"
        "#},
    );

    assert_eq!(
        package_labels(&repository, "packages/legacy/square.py"),
        ["py:legacy"]
    );
}

#[test]
fn labels_the_workspace_root_for_a_project_it_does_not_mention() {
    let repository = repository(WORKSPACE);
    repository.file("templates/shapes/pyproject.toml", SHAPES);

    assert_eq!(
        package_labels(&repository, "templates/shapes/square.py"),
        ["py:root"]
    );
}

#[test]
fn labels_nested_projects_without_a_workspace() {
    let repository = repository(ROOT);
    repository.file("libs/shapes/pyproject.toml", SHAPES);

    assert_eq!(
        package_labels(&repository, "libs/shapes/square.py"),
        ["py:shapes"]
    );
}

#[test]
fn labels_the_enclosing_project_for_a_fixture_project() {
    let repository = repository(ROOT);
    repository.file("tests/shapes/pyproject.toml", SHAPES);

    assert_eq!(
        package_labels(&repository, "tests/shapes/square.py"),
        ["py:root"]
    );
}

#[test]
fn labels_the_enclosing_project_for_members_of_a_fixture_workspace() {
    let repository = repository(ROOT);
    repository
        .file("tests/sample/pyproject.toml", WORKSPACE)
        .file("tests/sample/packages/shapes/pyproject.toml", SHAPES);

    assert_eq!(
        package_labels(&repository, "tests/sample/packages/shapes/square.py"),
        ["py:root"]
    );
}
