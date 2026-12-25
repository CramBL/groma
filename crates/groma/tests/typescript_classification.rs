use groma_test_util::{DEFAULT_CONFIG, TestRepository, files};
use indoc::indoc;

const LOCK_FILE: &str = indoc! {r"
    lockfileVersion: '9.0'
"};

fn repository() -> TestRepository {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(".groma.toml", DEFAULT_CONFIG)
        .commit("base")
        .checkout_new_branch("feature");
    repository
}

#[test]
fn separates_jsdoc_and_comments_from_typescript_code() {
    let repository = repository();
    repository
        .file(
            "shapes.ts",
            indoc! {r"
                /** Shapes module. */

                // Units are meters.
                export class Square {
                  /**
                   * Return the area.
                   */
                  area(width: number): number {
                    /* Plain block comment. */
                    /*** Decorative banner. ***/
                    /**/
                    return width * width; // not cached
                  }
                }
            "},
        )
        .commit("add shapes");

    assert_eq!(
        repository.dry_run().text_after("Lines changed: "),
        "+5 / -0 prod | +0 / -0 tests | +4 / -0 docs | +4 / -0 comments | +1 / -0 blank"
    );
}

#[test]
fn classifies_tsx_components_and_jsx_comments() {
    let repository = repository();
    repository
        .file(
            "Card.tsx",
            indoc! {r"
                /** Renders a card. */
                export function Card({ title }: { title: string }) {
                  return (
                    <section>
                      {/* Render the heading. */}
                      <h1>{title}</h1>
                    </section>
                  );
                }
            "},
        )
        .commit("add a React component");

    assert_eq!(
        repository.dry_run().text_after("Lines changed: "),
        "+7 / -0 prod | +0 / -0 tests | +1 / -0 docs | +1 / -0 comments | +0 / -0 blank"
    );
}

#[test]
fn classifies_javascript_jsx_and_module_extensions() {
    let repository = repository();
    files!(repository, {
        "widget.jsx" => r"
            #!/usr/bin/env node
            /** Renders a widget. */
            export function Widget() {
              return (
                <div>
                  {/* Comment inside JSX. */}
                  Hello
                </div>
              );
            }
        ",
        "helper.mjs" => r"
            // ESM helper.
            export const answer = 42;
        ",
        "legacy.cjs" => r"
            /* CommonJS helper. */
            module.exports = { answer: 42 };
        ",
    })
    .commit("add JavaScript files");

    assert_eq!(
        repository.dry_run().text_after("Lines changed: "),
        "+9 / -0 prod | +0 / -0 tests | +1 / -0 docs | +4 / -0 comments | +0 / -0 blank"
    );
}

#[test]
fn classifies_declaration_and_typescript_module_files() {
    let repository = repository();
    files!(repository, {
        "types.d.ts" => r"
            /** Public contract. */
            export interface Shape {
              // Width in meters.
              width: number;
            }
        ",
        "entry.mts" => r"
            // ESM TypeScript.
            export const version: number = 1;
        ",
        "compat.cts" => r"
            // CJS TypeScript.
            export const compat: boolean = true;
        ",
    })
    .commit("add TS module and declaration files");

    assert_eq!(
        repository.dry_run().text_after("Lines changed: "),
        "+5 / -0 prod | +0 / -0 tests | +1 / -0 docs | +3 / -0 comments | +0 / -0 blank"
    );
}

#[test]
fn counts_multiline_template_literals_as_code() {
    let repository = repository();
    repository
        .file(
            "query.ts",
            indoc! {r"
                export const query = `
                  // not a comment
                  /** not jsdoc */
                  select 1
                `;
            "},
        )
        .commit("add template literal");

    assert_eq!(
        repository.dry_run().text_after("Lines changed: "),
        "+5 / -0 prod | +0 / -0 tests | +0 / -0 docs | +0 / -0 comments | +0 / -0 blank"
    );
}

#[test]
fn classifies_vitest_in_source_tests_separately_from_production() {
    let repository = repository();
    repository
        .file(
            "math.ts",
            indoc! {r"
                export function add(a: number, b: number): number {
                  return a + b;
                }

                if (import.meta.vitest) {
                  /** Verifies addition. */
                  // Inline test comment.
                  const { it, expect } = import.meta.vitest;
                  it('adds', () => {
                    expect(add(1, 2)).toBe(3);
                  });
                }
            "},
        )
        .commit("add function with Vitest in-source tests");

    assert_eq!(
        repository.dry_run().text_after("Lines changed: "),
        "+3 / -0 prod | +6 / -0 tests | +1 / -0 docs | +1 / -0 comments | +1 / -0 blank"
    );
}

#[test]
fn classifies_each_side_by_its_own_extension_across_renames() {
    let repository = repository();
    repository
        .file(
            "Card.ts",
            indoc! {r"
                // Original TS file.
                export const card = <number>value;
                export const keep = 1;
                export const more = 2;
                export const extra = 3;
            "},
        )
        .commit("add Card.ts")
        .rename("Card.ts", "Card.tsx")
        .file(
            "Card.tsx",
            indoc! {r"
                // Original TS file.
                export function Card() {
                  return <div>card</div>;
                }
                export const keep = 1;
                export const more = 2;
                export const extra = 3;
            "},
        )
        .commit("rename to Card.tsx");

    let output = repository.dry_run_from("HEAD~1");

    assert_eq!(
        output.text_after("Lines changed: "),
        "+3 / -1 prod | +0 / -0 tests | +0 / -0 docs | +0 / -0 comments | +0 / -0 blank"
    );
    assert!(
        !output.stdout.contains("syntax error"),
        "renaming .ts to .tsx should parse each side with its own grammar:\n{output}"
    );
}

#[test]
fn separates_jsdoc_and_comments_from_code_in_test_files() {
    let repository = repository();
    repository
        .file(
            "shapes.test.ts",
            indoc! {r"
                /** Tests the shapes. */
                // Regression check.
                test('area', () => {
                  expect(4).toBe(4);
                });
            "},
        )
        .commit("test shapes");

    assert_eq!(
        repository.dry_run().text_after("Lines changed: "),
        "+0 / -0 prod | +3 / -0 tests | +1 / -0 docs | +1 / -0 comments | +0 / -0 blank"
    );
}

#[test]
fn reports_syntax_errors_near_the_changed_lines() {
    let repository = repository();
    repository
        .file(
            "broken.ts",
            indoc! {r"
                export function broken( {
                  return 1;
                }
            "},
        )
        .commit("add broken code");

    let parse_notices = repository
        .dry_run_json()
        .json_pretty("/report/files/0/content/parse_notices");

    assert!(
        parse_notices.contains("syntax error near line 1"),
        "{parse_notices}"
    );
}

#[test]
fn leaves_javascript_and_typescript_lock_files_out_of_the_size() {
    let repository = repository();
    repository
        .file("package-lock.json", LOCK_FILE)
        .file("yarn.lock", LOCK_FILE)
        .file("pnpm-lock.yaml", LOCK_FILE)
        .file("web/pnpm-lock.yaml", LOCK_FILE)
        .file("bun.lock", LOCK_FILE)
        .file("bun.lockb", LOCK_FILE)
        .commit("lock dependencies");

    assert_eq!(
        repository.dry_run().text_after("Lines changed: "),
        "+0 / -0 prod | +0 / -0 tests | +0 / -0 docs | +0 / -0 comments | +0 / -0 blank"
    );
}
