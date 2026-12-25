use groma_test_util::{DEFAULT_CONFIG, TestRepository, config, files};
use indoc::{formatdoc, indoc};

const NO_LABELS: [&str; 0] = [];
const PYTHON_CODE: &str = indoc! {r"
    value = 1
"};
const RUST_CODE: &str = indoc! {r"
    pub fn value() {}
"};
const TYPESCRIPT_CODE: &str = indoc! {r"
    export const value = 1;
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

fn typescript_package(name: &str) -> String {
    formatdoc! {r#"
        {{
          "name": "{name}"
        }}
    "#}
}

/// The package labels for a change that only adds a file at `path`.
fn package_labels(repository: &TestRepository, path: &str, content: &str) -> Vec<String> {
    repository
        .commit("set up")
        .file(path, content)
        .commit("add a file");
    repository.dry_run_json_from("HEAD~1").package_labels()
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
    let repository = repository_with_config(config!(
        r#"
        [python]
        package_label_prefix = "crate:"
        "#
    ));
    repository
        .file("Cargo.toml", rust_crate("shapes"))
        .file("pyproject.toml", python_project("shapes"))
        .file("src/lib.rs", RUST_CODE)
        .file("shapes/main.py", PYTHON_CODE)
        .commit("add both sides");

    let labels = repository.dry_run_json().package_labels();

    assert_eq!(labels, ["crate:shapes"]);
}

#[test]
fn counts_each_language_by_its_own_rules() {
    let repository = repository();
    repository
        .file("Cargo.toml", rust_crate("shapes"))
        .file("pyproject.toml", python_project("shapes"))
        .commit("set up");
    files!(repository, {
        "src/lib.rs" => r"
            /// Documented.
            pub fn value() {}
            ",
        "shapes/main.py" => r"
            # Commented.
            value = 1
            ",
        "shapes/test_main.py" => r"
            assert True
            ",
    })
    .commit("change both sides");

    let output = repository.dry_run_from("HEAD~1");

    assert!(
        output.stdout.contains(
            "+2 / -0 prod | +1 / -0 tests | +1 / -0 docs | +1 / -0 comments | +0 / -0 blank"
        ),
        "{output}"
    );
}

#[test]
fn labels_rust_workspace_and_nested_react_app_separately() {
    let repository = repository();
    files!(repository, {
        "Cargo.toml" => r#"
            [workspace]
            members = ["crates/*"]
        "#,
        "crates/silt-web/Cargo.toml" => r#"
            [package]
            name = "silt-web"
        "#,
        "crates/silt-design/Cargo.toml" => r#"
            [package]
            name = "silt-design"
        "#,
        "package.json" => r#"
            {
              "private": true,
              "packageManager": "pnpm@12.22.0"
            }
        "#,
        "web/package.json" => r#"{"name": "silt-web"}"#,
        "web/pnpm-workspace.yaml" => r"
            minimumReleaseAge: 1440
        ",
    });

    assert_eq!(
        package_labels(&repository, "crates/silt-web/src/lib.rs", RUST_CODE),
        ["crate:silt-web"]
    );
    assert_eq!(
        package_labels(
            &repository,
            "crates/silt-design/src/bridge.js",
            TYPESCRIPT_CODE
        ),
        ["crate:silt-design"]
    );
    assert_eq!(
        package_labels(&repository, "web/src/App.tsx", TYPESCRIPT_CODE),
        ["ts:silt-web"]
    );
    assert_eq!(
        package_labels(&repository, "web/src/nous.css", "body { margin: 0; }\n"),
        ["ts:silt-web"]
    );
    assert_eq!(
        package_labels(&repository, "web/e2e/fixture.ts", TYPESCRIPT_CODE),
        ["ts:silt-web"]
    );
    assert_eq!(
        package_labels(&repository, "web/playwright.config.ts", TYPESCRIPT_CODE),
        ["ts:silt-web"]
    );
    assert_eq!(
        package_labels(
            &repository,
            "packaging/agent-sdk/silt-session-store.ts",
            TYPESCRIPT_CODE
        ),
        NO_LABELS
    );
}

#[test]
fn folds_python_and_typescript_packages_into_one_package_count() {
    let repository = repository_with_config(config!(
        r"
        [publish]
        max_table_rows = 1
        "
    ));
    repository
        .file("Cargo.toml", rust_crate("engine"))
        .file("py/pyproject.toml", python_project("py-client"))
        .file("web/package.json", typescript_package("web-ui"))
        .commit("set up");
    files!(repository, {
        "src/lib.rs" => r"
            pub fn a() {}
            pub fn b() {}
            pub fn c() {}
            ",
        "py/client.py" => r"
            value = 1
            ",
        "web/src/App.tsx" => r"
            export const value = 1;
            ",
    })
    .commit("change all three packages");

    let comment = repository.dry_run_json_from("HEAD~1").comment();

    assert!(comment.contains("| _2 more packages_ |"), "{comment}");
}

#[test]
fn keeps_crate_html_and_snapshots_under_the_crate_when_a_root_package_json_exists() {
    let repository = repository();
    files!(repository, {
        "Cargo.toml" => r#"
            [workspace]
            members = ["crates/*"]
        "#,
        "crates/silt-local/Cargo.toml" => r#"
            [package]
            name = "silt-local"
        "#,
        "package.json" => r#"{"name": "root-web"}"#,
    });

    assert_eq!(
        package_labels(
            &repository,
            "crates/silt-local/src/fixtures/sample.html",
            "<html></html>\n"
        ),
        ["crate:silt-local"]
    );
    assert_eq!(
        package_labels(
            &repository,
            "crates/silt-local/tests/snapshots/output.snap",
            "snapshot\n"
        ),
        ["crate:silt-local"]
    );
    assert_eq!(
        package_labels(&repository, "src/theme.css", "body { color: red; }\n"),
        ["ts:root-web"]
    );
}
