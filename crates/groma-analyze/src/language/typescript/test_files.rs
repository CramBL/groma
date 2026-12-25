use camino::Utf8Path;

const TEST_DIRECTORIES: [&str; 7] = [
    "__mocks__",
    "__tests__",
    "cypress",
    "e2e",
    "playwright",
    "test",
    "tests",
];

const TEST_SETUP_STEMS: [&str; 8] = [
    "jest.setup",
    "setup-tests",
    "setupTests",
    "setup_tests",
    "test-setup",
    "testSetup",
    "test_setup",
    "vitest.setup",
];

const TEST_CONFIG_PREFIXES: [&str; 11] = [
    ".mocharc",
    "ava.config",
    "cypress.config",
    "jest.config",
    "karma.conf",
    "karma.config",
    "mocha.config",
    "playwright-ct.config",
    "playwright.config",
    "vitest.config",
    "vitest.workspace",
];

/// Whether a TypeScript or JavaScript source file holds test code by common naming, directory,
/// setup or test-runner configuration conventions.
pub(super) fn is_test_file(path: &Utf8Path) -> bool {
    if path.parent().is_some_and(has_test_directory_component) {
        return true;
    }
    let Some(stem) = path.file_stem() else {
        return false;
    };
    has_test_suffix(stem) || is_test_setup_stem(stem) || is_test_config_stem(stem)
}

fn has_test_directory_component(directory: &Utf8Path) -> bool {
    directory
        .components()
        .any(|component| TEST_DIRECTORIES.contains(&component.as_str()))
}

fn has_test_suffix(stem: &str) -> bool {
    matches!(
        Utf8Path::new(stem).extension(),
        Some("test" | "spec" | "test-d" | "spec-d")
    )
}

fn is_test_setup_stem(stem: &str) -> bool {
    TEST_SETUP_STEMS.contains(&stem)
}

fn is_test_config_stem(stem: &str) -> bool {
    TEST_CONFIG_PREFIXES.iter().any(|prefix| {
        stem.strip_prefix(prefix)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
    })
}
