# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

The section for a version is used as the body of its GitHub release, so it has to exist before the tag is pushed.

## [Unreleased]

## [0.8.1] - 2026-12-26

### Changed

- The PR summary comment's change table has a new `Comments` column to the right of `Docs`. Regular (non-doc) comment lines are no longer counted under `Other`, and are no longer listed in its "How this was counted" breakdown. `groma dry-run` tables and summaries show the same column.

## [0.8.0] - 2026-12-25

### Added

- Justfile support (`justfile`, `.justfile`, `*.just`): recognized as tooling by default (`paths.tooling`) and `#` comments are classified separately from recipes (keeping `#!` shebangs and multiline strings as tooling). ([#81](https://github.com/CramBL/groma/issues/81))
- Shell support (`.sh`, `.bash`): `#` comments are classified separately from shell commands (keeping shebang lines and `#` inside strings/heredocs as code). ([#84](https://github.com/CramBL/groma/issues/84))
- `c:<name>` and `cpp:<name>` package discovery from `CMakeLists.txt` `project(...)` declarations, including `examples/`/`benches/` recognition, `c.discover_packages` / `cpp.discover_packages`, custom prefixes/colors, and `[[c.groups]]` / `[[cpp.groups]]`. ([#80](https://github.com/CramBL/groma/issues/80))
- CMake support (`CMakeLists.txt`, `*.cmake`, `*.cmake.in`): `#` line comments and `#[[ ... ]]` bracket comments are classified separately from CMake commands. ([#79](https://github.com/CramBL/groma/issues/79))
- C++ support (`.cc`, `.cpp`, `.cxx`, `.hpp`, `.hh`, `.hxx`, `.ipp`, `.tpp`): code, Doxygen doc comments (`/** ... */`, `/*! ... */`, `///`, `//!`), and plain comments (`//`, `/* ... */`) are classified separately. ([#78](https://github.com/CramBL/groma/issues/78))
- C support (`.c`, `.h`): code, Doxygen doc comments (`/** ... */`, `/*! ... */`, `///`, `//!`), and plain comments (`//`, `/* ... */`) are classified separately. ([#83](https://github.com/CramBL/groma/issues/83))
- Default `paths.tests` now recognizes Rust `insta` snapshots (`**/snapshots/*.snap`) and `**/integration-tests/**` directories as test files. ([#82](https://github.com/CramBL/groma/issues/82))

### Changed

- Analysis artifacts are now schema version 5 (adding the `c` and `cpp` package languages), so use the same groma version for analyze and publish.

## [0.7.1] - 2026-12-25

### Added

- YAML support (`.yml`, `.yaml`): `#` comments in YAML files are classified separately from entries. ([#69](https://github.com/CramBL/groma/issues/69))
- TOML support (`.toml`): `#` comments in TOML files (including `Cargo.toml` and `pyproject.toml`) are classified separately from entries. ([#68](https://github.com/CramBL/groma/issues/68))
- `publish.columns` (`examples` and `benches`), `rules.missing_tests.satisfied_by`, and `rules.composition.docs_only_includes` / `tests_only_includes` let repositories control how `examples` and `benches` roll into summary table columns and participate in composition and missing-tests rules while keeping analysis factual. ([#66](https://github.com/CramBL/groma/issues/66))
- The PR summary comment's "How this was counted" section now lists the non-zero sub-buckets that make up the `Other` column (`examples`, `benches`, `ci`, `tooling`, `comments`, and `blank` when counted). ([#67](https://github.com/CramBL/groma/issues/67))
- `groma dry-run --explain[=tree|table]` and repeatable `--area <LABEL>` flags show per-file attribution, category, analyzer, and line-count buckets in terminal output (`--area` implies `--explain=tree`). ([#70](https://github.com/CramBL/groma/issues/70))

## [0.7.0] - 2026-12-25

### Added

- TypeScript and JavaScript support (`.ts`, `.tsx`, `.mts`, `.cts`, `.d.ts`, `.js`, `.jsx`, `.mjs`, `.cjs`): JSDoc/TSDoc comments, plain and JSX comments, Vitest `if (import.meta.vitest)` in-source tests, and test files, directories, setup files and runner configs are classified separately. Turn test detection off with `typescript.detect_tests = false`.
- HTML, CSS and SCSS support (`.html`, `.htm`, `.css`, `.scss`): HTML `<!-- ... -->`, CSS `/* ... */` and SCSS `// ...` comments are classified separately from code.
- `ts:<name>` labels for TypeScript and JavaScript packages (`package.json`), including npm, yarn, bun and pnpm workspaces, `[[typescript.groups]]`, and mixed repositories. Turn them off with `typescript.discover_packages = false`.
- `package-lock.json`, `yarn.lock`, `pnpm-lock.yaml`, `bun.lock` and `bun.lockb` are left out of the size by default.
- `[[workspace.groups]]`, `[[python.groups]]` and `[[typescript.groups]]` label several crates or packages under one label: a grouped package gets its group's label instead of its own, and the summary table folds the members of a group into a single row. A package can belong to several groups and gets the label of every one of them ([#36](https://github.com/CramBL/groma/issues/36)).

### Changed

- Analysis artifacts are now schema version 4 (adding the `typescript` package language), so use the same groma version for analyze and publish.

## [0.6.0] - 2026-12-24

### Added

- Python support: docstrings, comments and code are told apart, and test files are found by pytest's naming conventions and configuration. Turn the latter off with `python.detect_tests = false`.
- `py:<name>` labels for Python projects, including uv workspaces and repositories that mix Rust and Python. Turn them off with `python.discover_packages = false`.
- `uv.lock`, `poetry.lock` and `pylock.toml` are left out of the size by default, like `Cargo.lock`.
- `rules.size.multipliers` sets how much each kind of line counts toward the size label, for example `{ production = 2, tests = 0.3 }`.
- A collapsed section in the summary comment explains the size label, its multipliers, the `needs-tests` threshold and what was not counted.

### Fixed

- Doc comments and plain comments in Rust test code no longer count as test lines, and a comment in a test no longer satisfies `needs-tests`.
- Documentation inside test code fits both `tests-only` and `docs-only`, and gets `tests-only` on its own.

### Changed

- Blank lines no longer count in the summary table or toward size labels. `publish.count_blank_lines = true` counts them.
- Analysis artifacts are now schema version 3, so use the same groma version for analyze and publish.

## [0.5.1] - 2026-12-17

### Fixed

- Only the build script Cargo runs counts as part of a crate: a `build.rs` in a package that names a different build script or sets `build = false` is no longer labelled.
- Paths a manifest declares are resolved against the package directory, so relative spellings such as `./tools/../generate.rs` count as part of their crate on every platform.
- A `build` field that is neither a path nor a flag no longer costs a crate its other declared targets.
- The icon that signs off the summary comment no longer has a dark box behind it: it is transparent and draws itself in the ink and gold of the page's color scheme.

## [0.5.0] - 2026-12-13

### Added

- Root `scripts/` is now tooling instead of production: shown under Other, never `needs-tests`, and labeled `tooling-only` on its own. Extend it with `paths.tooling`.

### Changed

- Rust is parsed with `tree-sitter-rust-orchard`, which handles attributes on struct pattern fields and tuple elements.
- Release binaries are built with LTO and stripped, roughly halving their size.
- Linux release binaries are built on Ubuntu 22.04, so they run on glibc 2.35 and newer instead of 2.39.
- The minimum supported Rust version is now 1.95, the lowest that builds groma and its dependencies.
- Analysis artifacts are now schema version 2, so an older `groma publish` refuses them with a clear error. Use the same groma version for analyze and publish.
- The example workflows name every step, time out after 10 minutes, and publish checks out only the config. They no longer pass `GITHUB_TOKEN` to install-action, which didn't speed it up.

### Fixed

- A crate's own examples and benches, and declared `[[example]]` and `[[bench]]` targets, no longer count as production or trigger `needs-tests`. Example and bench lines are shown under Other.
- Parse notices only show up for syntax errors near the changed lines, not anywhere in the file.

## [0.4.0] - 2026-12-12

### Changed

- The summary comment's table ranks rows by changed lines, mixing crates with files and folding everything past `publish.max_table_rows` into one row.
- Size tiers count every changed line, not just production and test lines; binary files and `paths.ignore_for_size` paths stay out.
- CI lines are no longer production: the comment shows them under Other, and `groma dry-run` prints a `ci` figure.

### Fixed

- Repository-level files (CI, documentation, scripts, root configuration) no longer get a `crate:<name>` label.
- Target paths declared in a crate's manifest, such as a `[[bin]]` outside `src`, count as that crate's files.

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
