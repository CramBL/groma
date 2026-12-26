<div align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/CramBL/groma/trunk/artwork/groma-logo-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/CramBL/groma/trunk/artwork/groma-logo-light.svg">
  <img alt="groma" src="https://raw.githubusercontent.com/CramBL/groma/trunk/artwork/groma-logo.svg">
</picture>
<p><strong>groma: AST-aware PR summaries and smart labels for Rust, Python, TypeScript and JavaScript repositories.</strong></p>
<p>
  <a href="https://crates.io/crates/groma"><img alt="crates.io" src="https://img.shields.io/crates/v/groma"></a>
  <a href="https://github.com/CramBL/groma/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/CramBL/groma/total"></a>
  <a href="https://github.com/CramBL/groma/actions/workflows/ci.yml?query=branch%3Atrunk"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/CramBL/groma/ci.yml?branch=trunk&label=CI"></a>
  <a href="#license"><img alt="License" src="https://img.shields.io/crates/l/groma"></a>
  <a href="https://github.com/CramBL/groma/blob/trunk/Cargo.toml"><img alt="MSRV" src="https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2FCramBL%2Fgroma%2Ftrunk%2FCargo.toml&query=%24.workspace.package%5B%27rust-version%27%5D&label=MSRV&color=blue"></a>
</p>
</div>

A CLI tool that analyzes Rust, Python, TypeScript and JavaScript pull request diffs using tree-sitter and maintains PR labels and a single summary comment on GitHub.

`groma` reads the diff directly from git, classifies every added and deleted line of Rust, Python, TypeScript and JavaScript code into production, test, documentation, comment or blank lines, and derives:

- **Labels:** touched workspace crates (`crate:<name>`, for the files a crate builds or tests) or the groups that contain them, size tiers (`size/XS`–`size/XXL`), single-category labels (`docs-only`, `tests-only`, `ci-only`, `tooling-only`), and `needs-tests` when production code changes without test changes.
- **Summary comment:** a single comment updated in place on each push.

Example summary comment rendered on a pull request:

> > [!WARNING]
> > **Missing tests:** `+4 / -0` production lines changed with no test changes detected.
> > Add tests, apply the `no-tests-needed` label, or include `[skip-tests]` in the PR description.
>
> |                     |        Prod | Tests |        Docs |    Comments |       Other |
> | ------------------- | ----------: | ----: | ----------: | ----------: | ----------: |
> | `crate:chunk-cache` |     +4 / -0 |     0 |     +1 / -0 |     +1 / -0 |           0 |
> | `docs/guide.md`     |           0 |     0 |     +1 / -0 |           0 |           0 |
> | **Total**           | **+4 / -0** | **0** | **+2 / -0** | **+1 / -0** |       **0** |
>
> <details open>
> <summary>How this was counted</summary>
>
> - `size/XS`: 7 changed lines
> - `needs-tests`: more than 3 production lines changed without test changes
> - Not counted: 2 blank lines, `Cargo.lock`
>
> </details>

## Design

- **Dual-revision AST parsing:** Both the base and head revisions of modified Rust, Python, TypeScript, JavaScript, C, C++, CMake, Shell, Just, HTML, CSS, SCSS, TOML and YAML files are parsed so deleted lines are classified against the old revision and added lines against the new revision. `#[cfg(test)]`, `cfg(all/any(test, ...))`, `#[test]`, configured attributes (such as `tokio::test`), `if (import.meta.vitest)` blocks, doc comments (including Doxygen `/** ... */`, `/*! ... */`, `///`, `//!`), and plain comments (including HTML `<!-- ... -->`, CSS `/* ... */`, SCSS `// ...` and CMake/Shell/Just/TOML/YAML `# ...`) are classified separately. Files with syntax errors are still classified, with a notice.
- **TypeScript and JavaScript tests:** `*.test.*`, `*.spec.*`, `*.test-d.*`, `*.spec-d.*`, common test setup files (`test-setup.*`, `setupTests.*`, `vitest.setup.*`, `jest.setup.*`), test runner configs (`vitest.config.*`, `jest.config.*`, `playwright.config.*`, `cypress.config.*`, and similar), and files under `__tests__/`, `__mocks__/`, `e2e/`, `test/`, `tests/`, `playwright/` or `cypress/` are test files. `if (import.meta.vitest)` blocks inside source files count as tests too. `typescript.detect_tests = false` leaves only `paths.tests`. `/** ... */` JSDoc/TSDoc comments count as documentation, and comment-only JSX `{/* ... */}` expressions count as comments.
- **Python tests:** `conftest.py`, `tests.py`, `test_*.py` and `*_test.py` are test files anywhere. The nearest pytest configuration in `pytest.toml` or `pyproject.toml` adds its `python_files` patterns and the helpers in its `testpaths`. Packages, projects and the uv `module-root` inside `testpaths` stay production, since many projects point it at their own code. `python.detect_tests = false` leaves only `paths.tests`. Docstrings count as documentation.
- **Python packages:** A project with a named `pyproject.toml` owns the Python files below it and gets a `py:<name>` label. In a uv workspace only the root and the directories `members` matches are packages. Projects among the tests of another Python project, or in directories such as `tests/fixtures`, are test data and belong to whatever encloses them.
- **TypeScript and JavaScript packages:** A package with a named `package.json` owns the TypeScript/JavaScript source files, `package.json`, `tsconfig*.json`/`jsconfig*.json`, stylesheets (`.css`, `.scss`, `.sass`, `.less`), HTML files (`.html`, `.htm`) and `.snap` test snapshots below it and gets a `ts:<name>` label (scoped names such as `@acme/web` are kept verbatim). Cargo crates still take priority for files inside a crate's own directories. In an npm, yarn, bun or pnpm workspace (`package.json` `"workspaces"` or `pnpm-workspace.yaml` with `packages:`) only the root (if named) and matched members are packages. Packages among tests or fixtures belong to whatever encloses them.
- **Mixed repositories:** Rust files belong to their crate, Python files to their project and TypeScript/JavaScript files to their package, so mixed repositories get separate `crate:`, `py:` and `ts:` labels. Loose scripts outside any project or package get no label, except below a crate's own directories such as `src/` or `tests/`.
- **Crate ownership:** a file belongs to a crate when it sits under the crate's `src/`, `tests/`, `examples/` or `benches/`, is its `Cargo.toml` or build script, or is a target path the crate's manifest declares. Files under a crate's `examples/` or `benches/`, and declared `[[example]]` and `[[bench]]` targets, count as that crate's examples and benches.
- **Grouped packages:** `[[workspace.groups]]`, `[[python.groups]]` and `[[typescript.groups]]` label several crates or packages under one label. A package in a group gets that label instead of its own `crate:`, `py:` or `ts:` label, and the change table folds the members of a group into a single row. A package may belong to several groups and gets the label of every one of them; a member that matches no package is ignored, so a group can be declared before its packages exist.
- **Ranked change table:** the summary comment lists one row per group, one row per crate and one row per file that belongs to no crate, largest change first. Rows beyond `publish.max_table_rows` are folded into a single `N more …` row, and the total always covers every counted file.
- **Explained labels:** a collapsed section under the table lists what went into the labels: the size with any multipliers, the `needs-tests` threshold, and which blank lines and files were not counted.
- **Every line with content counts:** the size tier counts production, test, documentation, comment, CI, tooling, example and bench lines alike; only blank lines, binary files and paths matching `paths.ignore_for_size` stay out. Blank lines are noted under the table instead; `publish.count_blank_lines = true` counts them, under Other. CI, tooling, example and bench lines are shown under Other rather than as production, and never trigger `needs-tests`.
- **Repository tooling:** files matching `paths.tooling` (the root `scripts/` directory by default) are neither production nor tests. They never trigger `needs-tests`, and a pull request that only changes them gets `tooling-only`. Add your own conventions, such as `tools/**` or `xtask/**`; a tooling file inside a crate still counts toward that crate.
- **Fork-safe two-phase execution:** Analysis runs with read-only permissions and emits only measured facts (`groma-analysis.json`). Publishing runs from the default branch with write permissions, verifies the commit SHA against GitHub, and recomputes labels and comment text from the trusted config.
- **Stacked PR support:** Each PR in a stack is diffed against its parent branch rather than the default branch. Stale analysis runs from an older base or commit are skipped during publish.
- **Idempotent updates:** Labels and the summary comment are only modified when their computed state changes. Labels outside `groma`'s configured set are never modified or removed.

## Usage

Install the binary (published on crates.io as `groma`):

```sh
cargo install groma
```

Add `.groma.toml` at the repository root (or `.github/groma.toml`). All fields have defaults; the minimal valid configuration is:

```toml
schema_version = 1
```

Validate the configuration and print the resolved set of managed labels:

```sh
groma validate-config
```

Preview planned label changes, warnings, and the rendered comment against the current local branch without contacting GitHub:

```sh
groma dry-run
groma dry-run --existing-label bug --pr-body "Refactoring only [skip-tests]"
```

<details>
<summary>Example <code>groma dry-run</code> output</summary>

```text
groma dry-run (NO CHANGES APPLIED)
Range:   main (faf124b) .. HEAD (3432c2e)
Base:    from default branch
Config:  .groma.toml (schema v1)
Dialect: github

[Analysis Summary]
Files changed: 3 (1 excluded from size: Cargo.lock)
Areas touched: crate:chunk-cache
Lines changed: +4 / -0 prod | +0 / -0 tests | +2 / -0 docs | +0 / -0 ci | +1 / -0 comments | +2 / -0 blank
Effective size: 7 changed lines -> size/XS

[Planned Label Actions]
  ~ CREATE     crate:chunk-cache    (#1d76db - "Touches chunk-cache")
  ~ CREATE     size/XS              (#009900 - "Up to 25 changed lines")
  ~ CREATE     needs-tests          (default color)
  + ADD        crate:chunk-cache
  + ADD        size/XS
  + ADD        needs-tests
  - REMOVE     size/L               (stale managed label)
  = KEEP       bug                  (manual label - untouched)

[Warnings & Notices]
  ! WARN [missing-tests]: 4 production lines changed with 0 test lines changed
    (threshold: >3). Add tests or apply `no-tests-needed` / `[skip-tests]`.

[Planned Comment Action]
  Action: CREATE sticky comment (marker: <!-- groma:summary -->, 816 / 60,000 bytes)
```

</details>

## GitHub Actions

Reference workflows are provided in [`examples/github-actions`](examples/github-actions):

| Workflows                     | Behavior                                                                                                                                                                                                                                                                                        |
| ----------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `analyze.yml` + `publish.yml` | Two-workflow setup for repositories that accept pull requests from forks. `analyze` runs read-only and uploads `groma-analysis.json`; `publish` runs on the default branch with write access, verifies the commit against GitHub, recomputes outputs from the trusted config, and applies them. |
| `run.yml`                     | Single-workflow setup for repositories where all pull requests originate from repository branches.                                                                                                                                                                                              |

`publish` and `run` read `GITHUB_TOKEN` and `GITHUB_REPOSITORY` from the environment automatically.

## Commands

| Command                 | Description                                                                                                                     |
| ----------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| `groma validate-config` | Validate the configuration file and list managed labels.                                                                        |
| `groma dry-run`         | Analyze a local branch and print planned label actions and comment output without network access.                               |
| `groma analyze`         | Analyze a pull request read-only and write `groma-analysis.json`.                                                               |
| `groma publish`         | Apply labels and the summary comment from an analysis file using the trusted config (`--dry-run` performs read-only API calls). |
| `groma run`             | Analyze and publish in a single step.                                                                                           |

Common options and environment variables:

- `--explain[=tree|table]` — show a per-file attribution breakdown in `dry-run` (defaults to `tree`).
- `--area <LABEL>` — filter `dry-run` attribution output to one or more area labels (repeatable; implies `--explain=tree`).
- `--format json` — emit machine-readable JSON from `dry-run`, `publish`, and `run`.
- `--color auto|always|never` — control ANSI color output.
- `--log-format pretty|json` — set log formatting.
- `RUST_LOG=groma=debug` — enable diagnostic tracing.

## Configuration

Only keys that differ from defaults need to be specified in `.groma.toml`.

- Size labels count every changed line: production, test, documentation, comments, CI, tooling, examples and benches. Blank lines (unless `publish.count_blank_lines` is set), binary files and paths matching `paths.ignore_for_size` are excluded.
- `[[workspace.groups]]`, `[[python.groups]]` and `[[typescript.groups]]` group packages under a label of their own: `label`, the package names in `members`, and an optional `color` and `description`. A grouped package loses its own label, and two groups may share a package. Groups need the package discovery of their language (`workspace.auto_discover_cargo`, `python.discover_packages`, `typescript.discover_packages`), a label no rule manages, and at least one member.
- `rules.size.multipliers` weighs kinds of lines differently toward the size label. For example, `multipliers = { production = 2, tests = 0.3 }` suits a project where small changes come with many test lines. `0` leaves a kind out. The total is rounded to whole lines, and the summary table keeps showing actual line counts. `blank_lines` only applies with `publish.count_blank_lines = true`.
- Unknown keys and invalid values are rejected during config parsing, with line and column diagnostics where applicable.

<details>
<summary>Default <code>.groma.toml</code></summary>

```toml
schema_version = 1

[workspace]
auto_discover_cargo = true      # one crate:<name> label per Cargo package
crate_label_prefix = "crate:"
crate_label_color = "1d76db"
groups = []                     # [[workspace.groups]] label = "area:core", members = ["groma-model", "groma-rules"]

[paths]
ignore_for_size = [
  "**/Cargo.lock",
  "**/uv.lock",
  "**/poetry.lock",
  "**/pylock.toml",
  "**/pylock.*.toml",
  "**/package-lock.json",
  "**/yarn.lock",
  "**/pnpm-lock.yaml",
  "**/bun.lock",
  "**/bun.lockb",
]
tests = ["**/tests/**", "**/tests.rs", "**/test/**", "**/__tests__/**", "**/__mocks__/**", "**/__snapshots__/**", "**/snapshots/*.snap", "**/integration-tests/**", "**/e2e/**"]
docs = ["docs/**", "**/*.md"]
ci = [".github/**", ".gitlab-ci.yml", ".forgejo/**"]
examples = ["examples/**"]      # plus every crate's own examples, found through Cargo
benches = ["benches/**"]        # plus every crate's own benches, found through Cargo
tooling = ["scripts/**", "justfile", "**/justfile", "**/*.just"]

[rust]
test_attributes = ["proptest", "rstest", "tokio::test", "test_case", "wasm_bindgen_test", "serial_test::serial", "test_log::test"]

[python]
detect_tests = true             # find test files by pytest's conventions and configuration
discover_packages = true        # one label per Python project
package_label_prefix = "py:"
package_label_color = "3572a5"
groups = []                     # [[python.groups]] label = "area:qa", members = ["qa-suite"]

[typescript]
detect_tests = true             # find TS/JS test files, test directories and test runner configs
discover_packages = true        # one label per TypeScript/JavaScript package
package_label_prefix = "ts:"
package_label_color = "3178c6"
groups = []                     # [[typescript.groups]] label = "area:frontend", members = ["@acme/web"]

[c]
discover_packages = true        # one label per CMake C project
package_label_prefix = "c:"
package_label_color = "555555"
groups = []                     # [[c.groups]] label = "area:sdk-c", members = ["GeoTraceC"]

[cpp]
discover_packages = true        # one label per CMake C++ project
package_label_prefix = "cpp:"
package_label_color = "f34b7d"
groups = []                     # [[cpp.groups]] label = "area:sdk-cpp", members = ["GeoTraceCpp"]

[rules.size]
enabled = true
# How much a changed line of each kind counts toward the size label
multipliers = { production = 1.0, tests = 1.0, docs = 1.0, comments = 1.0, ci = 1.0, tooling = 1.0, examples = 1.0, benches = 1.0, blank_lines = 1.0 }
thresholds = [
  { label = "size/XS",  max_lines = 25,   color = "009900", description = "Up to 25 changed lines" },
  { label = "size/S",   max_lines = 100,  color = "77bb00", description = "26-100 changed lines" },
  { label = "size/M",   max_lines = 300,  color = "eebb00", description = "101-300 changed lines" },
  { label = "size/L",   max_lines = 600,  color = "ee9900", description = "301-600 changed lines" },
  { label = "size/XL",  max_lines = 1200, color = "ee5500", description = "601-1200 changed lines" },
  { label = "size/XXL",                   color = "ee0000", description = "Over 1200 changed lines" },
]

[rules.composition]
enabled = true
docs_only_label = "docs-only"
tests_only_label = "tests-only"
ci_only_label = "ci-only"
tooling_only_label = "tooling-only"
docs_only_includes = []         # e.g. ["examples"]
tests_only_includes = []        # e.g. ["benches"]

[rules.missing_tests]
enabled = true
min_prod_lines = 15
label = "needs-tests"
opt_out_labels = ["no-tests-needed"]
opt_out_body_markers = ["[skip-tests]"]
severity = "warn"               # "warn" or "info"
satisfied_by = ["tests"]        # any of "tests", "examples", "benches"

[publish]
comment_marker = "<!-- groma:summary -->"
create_missing_labels = true
max_comment_bytes = 60000
max_table_rows = 10
show_logo = true
count_blank_lines = false       # true counts them under Other and toward the size label
columns = { examples = "other", benches = "other" } # "other", "docs", "tests", or "production"
```

</details>

## Stacked pull requests

When a pull request targets another pull request's branch, `groma` scopes the diff to that PR's own commits:

- Locally, `dry-run` and `analyze` resolve the parent branch from `gh-stack` metadata or `branch.<name>.gh-merge-base`, falling back to the default branch.
- On GitHub, `publish` and `run` use the PR's base branch as the base of the diff.
- If a PR is retargeted or updated after an analysis run begins, `publish` skips the outdated artifact rather than overwriting newer state.

## Development

Tasks are defined in the `justfile` for [just](https://github.com/casey/just):

| Recipe                            | Runs                                                                                           |
| --------------------------------- | ---------------------------------------------------------------------------------------------- |
| `just check` (`c`)                | `cargo check`                                                                                  |
| `just clippy` (`l`)               | `cargo clippy` with warnings denied                                                            |
| `just test` (`t`)                 | test suite via `cargo-nextest`                                                                 |
| `just doc` (`d`)                  | `cargo doc` with warnings denied                                                               |
| `just ci`                         | format, clippy, `typos`, `cargo-shear`, docs, tests, `cargo-msrv`, `osv-scanner`, and `zizmor` |
| `just bump <major\|minor\|patch>` | bump workspace version (requires `cargo-edit`)                                                 |

Integration tests run the compiled `groma` binary against temporary git repositories and a local mock GitHub API.

## License

Licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
