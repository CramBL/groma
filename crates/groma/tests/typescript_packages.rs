use groma_test_util::{DEFAULT_CONFIG, TestRepository, config, files};
use indoc::{formatdoc, indoc};

const NO_LABELS: [&str; 0] = [];
const CODE: &str = indoc! {r"
    export const value = 1;
"};

fn package_json(name: &str) -> String {
    formatdoc! {r#"
        {{
          "name": "{name}"
        }}
    "#}
}

fn repository(manifest: &str) -> TestRepository {
    repository_with_config(DEFAULT_CONFIG, manifest)
}

fn repository_with_config(config: &str, manifest: &str) -> TestRepository {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(".groma.toml", config)
        .file("package.json", manifest)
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
    repository.dry_run_json_from("HEAD~1").package_labels()
}

#[test]
fn labels_the_package_a_typescript_or_javascript_file_belongs_to() {
    let repository = repository(&package_json("silt-web"));

    assert_eq!(package_labels(&repository, "src/App.tsx"), ["ts:silt-web"]);
    assert_eq!(package_labels(&repository, "public/sw.js"), ["ts:silt-web"]);
    assert_eq!(
        package_labels(&repository, "tsconfig.app.json"),
        ["ts:silt-web"]
    );
}

#[test]
fn keeps_scoped_package_names_verbatim() {
    let repository = repository(&package_json("@acme/web"));

    assert_eq!(
        package_labels(&repository, "src/index.ts"),
        ["ts:@acme/web"]
    );
}

#[test]
fn labels_nothing_without_a_package_name() {
    let repository = repository(indoc! {r#"
        {
          "private": true,
          "packageManager": "pnpm@12.22.0"
        }
    "#});

    assert_eq!(package_labels(&repository, "src/index.ts"), NO_LABELS);
}

#[test]
fn labels_stylesheets_html_and_snapshots_under_a_package() {
    let repository = repository(&package_json("silt-web"));

    assert_eq!(package_labels(&repository, "src/nous.css"), ["ts:silt-web"]);
    assert_eq!(
        package_labels(&repository, "src/Modal.scss"),
        ["ts:silt-web"]
    );
    assert_eq!(package_labels(&repository, "index.html"), ["ts:silt-web"]);
    assert_eq!(
        package_labels(&repository, "src/__snapshots__/App.test.tsx.snap"),
        ["ts:silt-web"]
    );
}

#[test]
fn labels_nothing_for_unrelated_files() {
    let repository = repository(&package_json("silt-web"));

    assert_eq!(package_labels(&repository, "data/sample.json"), NO_LABELS);
    assert_eq!(package_labels(&repository, "notes.txt"), NO_LABELS);
}

#[test]
fn labels_nothing_when_discovery_is_off() {
    let config = config!(
        r"
        [typescript]
        discover_packages = false
        "
    );
    let repository = repository_with_config(config, &package_json("silt-web"));

    assert_eq!(package_labels(&repository, "src/App.tsx"), NO_LABELS);
}

#[test]
fn labels_npm_and_yarn_workspace_members_and_honors_exclusions() {
    let repository = repository(indoc! {r#"
        {
          "name": "root",
          "private": true,
          "workspaces": ["packages/*", "!packages/fixtures"]
        }
    "#});
    files!(repository, {
        "packages/web/package.json" => r#"{"name": "@acme/web"}"#,
        "packages/fixtures/package.json" => r#"{"name": "fixture"}"#,
        "templates/starter/package.json" => r#"{"name": "starter"}"#,
    });

    assert_eq!(
        package_labels(&repository, "packages/web/src/App.tsx"),
        ["ts:@acme/web"]
    );
    assert_eq!(
        package_labels(&repository, "packages/fixtures/index.ts"),
        ["ts:root"]
    );
    assert_eq!(
        package_labels(&repository, "templates/starter/index.ts"),
        ["ts:root"]
    );
}

#[test]
fn labels_yarn_object_workspace_members() {
    let repository = repository(indoc! {r#"
        {
          "private": true,
          "workspaces": {
            "packages": ["apps/*"]
          }
        }
    "#});
    files!(repository, {
        "apps/web/package.json" => r#"{"name": "web"}"#,
        "templates/demo/package.json" => r#"{"name": "demo"}"#,
    });

    assert_eq!(
        package_labels(&repository, "apps/web/src/main.tsx"),
        ["ts:web"]
    );
    assert_eq!(
        package_labels(&repository, "templates/demo/src/main.ts"),
        NO_LABELS
    );
}

#[test]
fn labels_pnpm_workspace_members() {
    let repository = repository(indoc! {r#"
        {
          "private": true
        }
    "#});
    files!(repository, {
        "pnpm-workspace.yaml" => r"
            packages:
              - 'packages/*'
              - '!packages/ignored'
        ",
        "packages/ui/package.json" => r#"{"name": "@acme/ui"}"#,
        "packages/ignored/package.json" => r#"{"name": "ignored"}"#,
    });

    assert_eq!(
        package_labels(&repository, "packages/ui/src/Button.tsx"),
        ["ts:@acme/ui"]
    );
    assert_eq!(
        package_labels(&repository, "packages/ignored/index.ts"),
        NO_LABELS
    );
}

#[test]
fn treats_pnpm_workspace_yaml_without_packages_key_as_standalone_package() {
    let repository = repository(indoc! {r#"
        {
          "private": true,
          "packageManager": "pnpm@12.22.0"
        }
    "#});
    files!(repository, {
        "web/package.json" => r#"{"name": "silt-web"}"#,
        "web/pnpm-workspace.yaml" => r"
            minimumReleaseAge: 1440
        ",
    });

    assert_eq!(
        package_labels(&repository, "web/src/App.tsx"),
        ["ts:silt-web"]
    );
}

#[test]
fn labels_nested_packages_without_a_workspace() {
    let repository = repository(&package_json("root"));
    repository.file("libs/shapes/package.json", package_json("shapes"));

    assert_eq!(
        package_labels(&repository, "libs/shapes/square.ts"),
        ["ts:shapes"]
    );
}

#[test]
fn labels_the_enclosing_package_for_fixture_packages_under_tests() {
    let repository = repository(&package_json("root"));
    files!(repository, {
        "tests/sample/package.json" => r#"{"name": "sample"}"#,
        "e2e/sample/package.json" => r#"{"name": "e2e-sample"}"#,
    });

    assert_eq!(
        package_labels(&repository, "tests/sample/index.ts"),
        ["ts:root"]
    );
    assert_eq!(
        package_labels(&repository, "e2e/sample/index.ts"),
        ["ts:root"]
    );
}

#[test]
fn labels_typescript_packages_by_group() {
    let repository = repository_with_config(
        config!(
            r#"
            [[typescript.groups]]
            label = "area:frontend"
            members = ["@acme/web", "@acme/ui"]
            "#
        ),
        indoc! {r#"
            {
              "private": true,
              "workspaces": ["packages/*"]
            }
        "#},
    );
    files!(repository, {
        "packages/web/package.json" => r#"{"name": "@acme/web"}"#,
        "packages/ui/package.json" => r#"{"name": "@acme/ui"}"#,
    })
    .commit("set up");
    files!(repository, {
        "packages/web/src/App.tsx" => r"
            export const value = 1;
        ",
        "packages/ui/src/Button.tsx" => r"
            export const value = 1;
        ",
    })
    .commit("touch both frontend packages");

    let labels = repository.dry_run_json_from("HEAD~1").desired_labels();

    assert!(
        labels.iter().any(|label| label == "area:frontend"),
        "{labels:?}"
    );
    assert!(
        !labels.iter().any(|label| label.starts_with("ts:")),
        "{labels:?}"
    );
}
