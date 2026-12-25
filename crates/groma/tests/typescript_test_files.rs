use groma_test_util::{DEFAULT_CONFIG, TestRepository, config};
use indoc::indoc;
use rstest::rstest;

const CODE: &str = indoc! {r"
    export const value = 1;
"};

fn repository(config: &str) -> TestRepository {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(".groma.toml", config)
        .commit("base")
        .checkout_new_branch("feature");
    repository
}

/// Whether a file added at `path` counts as test code.
fn is_test(repository: &TestRepository, path: &str) -> bool {
    repository.file(path, CODE).commit("add a file");
    repository
        .dry_run_from("HEAD~1")
        .stdout
        .contains("| +1 / -0 tests |")
}

#[rstest]
fn recognizes_conventional_test_file_names(
    #[values(
        "src/App.test.tsx",
        "src/accounts.test.ts",
        "src/utils.test.js",
        "src/utils.test.mjs",
        "web/e2e/asks.spec.ts",
        "src/widget.spec.jsx",
        "src/types.test-d.ts",
        "src/types.spec-d.mts"
    )]
    path: &str,
) {
    assert!(is_test(&repository(DEFAULT_CONFIG), path));
}

#[rstest]
fn recognizes_test_directories_and_helpers(
    #[values(
        "src/__tests__/Card.tsx",
        "src/__mocks__/fs.ts",
        "web/e2e/fixture.ts",
        "web/e2e/global-setup.ts",
        "web/e2e/real-transcript.mjs",
        "test/helpers.ts",
        "cypress/support/commands.ts",
        "playwright/fixtures.ts"
    )]
    path: &str,
) {
    assert!(is_test(&repository(DEFAULT_CONFIG), path));
}

#[rstest]
fn recognizes_test_setup_and_runner_config_files(
    #[values(
        "web/src/test-setup.ts",
        "src/setupTests.ts",
        "src/setup-tests.js",
        "vitest.setup.ts",
        "jest.setup.mjs",
        "web/playwright.config.ts",
        "playwright-ct.config.ts",
        "vitest.config.ts",
        "vitest.config.unit.mts",
        "vitest.workspace.ts",
        "jest.config.js",
        "jest.config.cjs",
        "cypress.config.ts",
        "karma.conf.js",
        "ava.config.mjs",
        ".mocharc.cjs"
    )]
    path: &str,
) {
    assert!(is_test(&repository(DEFAULT_CONFIG), path));
}

#[rstest]
fn leaves_production_and_build_config_files_alone(
    #[values(
        "web/src/App.tsx",
        "web/src/latest.ts",
        "web/src/inspect.ts",
        "web/vite.config.ts",
        "eslint.config.mjs",
        "web/public/sw.js",
        "src/testing/helpers.ts"
    )]
    path: &str,
) {
    assert!(!is_test(&repository(DEFAULT_CONFIG), path));
}

#[test]
fn recognizes_conventions_next_to_custom_test_paths() {
    let repository = repository(config!(
        r#"
        [paths]
        tests = ["checks/**"]
    "#
    ));

    assert!(is_test(&repository, "src/App.test.tsx"));
    assert!(is_test(&repository, "web/e2e/fixture.ts"));
}

#[test]
fn recognizes_non_source_files_in_test_and_snapshot_directories() {
    let repository = repository(DEFAULT_CONFIG);

    assert!(is_test(&repository, "web/e2e/fake-claude-busy.sh"));
    assert!(is_test(
        &repository,
        "packages/excalidraw/components/__snapshots__/App.test.tsx.snap"
    ));
    assert!(is_test(&repository, "src/__tests__/fixture.json"));
    assert!(is_test(&repository, "src/__mocks__/data.json"));
}

#[test]
fn only_uses_configured_paths_when_detection_is_off() {
    let repository = repository(config!(
        r"
        [typescript]
        detect_tests = false
        "
    ));

    assert!(!is_test(&repository, "src/App.test.tsx"));
    assert!(!is_test(&repository, "web/src/test-setup.ts"));
    assert!(!is_test(&repository, "web/playwright.config.ts"));
    assert!(!is_test(&repository, "cypress/support/commands.ts"));
    assert!(is_test(&repository, "tests/helpers.ts"));
    assert!(is_test(&repository, "web/e2e/fixture.ts"));
}
