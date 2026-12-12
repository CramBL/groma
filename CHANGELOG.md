# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

The section for a version is used as the body of its GitHub release, so it has to exist before the tag is pushed.

## [Unreleased]

### Changed

- The table in the summary comment ranks its rows by changed lines and mixes crates with files: one row per crate, one row per file that belongs to no crate, and a single `N more …` row for everything beyond `publish.max_table_rows`.

### Fixed

- Files that are not part of a crate's build or test surface (CI workflows, documentation, scripts, root configuration) are no longer attributed to the crate whose directory they sit in, so a repository-level change no longer gets a `crate:<name>` label.
## [0.3.0] - 2026-12-12

### Added

- The summary comment ends with the groma icon, linked to the project. `publish.show_logo = false` leaves it out.

### Changed

- The summary comment no longer repeats the pull request's labels or its position in a stack, which the pull request page already shows.
- The table in the summary comment drops its `Area` column header, since the row names are the crate labels.

## [0.2.0] - 2026-12-11

### Changed

- The default `rust.test_attributes` list also covers `test_case`, `wasm_bindgen_test`, `serial_test::serial` and `test_log::test` ([#8](https://github.com/CramBL/groma/pull/8)).
- `groma-analyze`: `LineClassificationInput` gained a `module_gates` field. This is a breaking change for code that constructs it directly ([#7](https://github.com/CramBL/groma/pull/7)).
- The integration test fixtures are written as `indoc` blocks instead of escaped one-line string literals ([#6](https://github.com/CramBL/groma/pull/6)).

### Fixed

- `needs-tests` no longer fires on CI-only, example and bench changes; it only counts production lines in source files ([#5](https://github.com/CramBL/groma/pull/5), fixes [#2](https://github.com/CramBL/groma/issues/2)).
- Files included through `#[cfg(test)] mod name;` are reported as `test` and their lines count as test lines ([#7](https://github.com/CramBL/groma/pull/7), fixes [#3](https://github.com/CramBL/groma/issues/3)).
- A qualified test attribute such as `#[rstest::rstest]` is recognised when a single-segment `rust.test_attributes` entry matches its final segment ([#8](https://github.com/CramBL/groma/pull/8), fixes [#4](https://github.com/CramBL/groma/issues/4)).
