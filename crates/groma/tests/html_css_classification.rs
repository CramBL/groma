use groma_test_util::{DEFAULT_CONFIG, TestRepository, files};
use indoc::indoc;

fn repository() -> TestRepository {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(".groma.toml", DEFAULT_CONFIG)
        .commit("base")
        .checkout_new_branch("feature");
    repository
}

#[test]
fn separates_html_comments_from_markup() {
    let repository = repository();
    repository
        .file(
            "index.html",
            indoc! {r#"
                <!doctype html>
                <!-- Page shell. -->
                <html lang="en">
                  <body>
                    <!--
                      Multiline comment.
                    -->
                    <h1>Hello</h1> <!-- inline comment -->
                  </body>
                </html>
            "#},
        )
        .commit("add index.html");

    assert_eq!(
        repository.dry_run().text_after("Lines changed: "),
        "+6 / -0 prod | +0 / -0 tests | +0 / -0 docs | +4 / -0 comments | +0 / -0 blank"
    );
}

#[test]
fn separates_css_comments_from_rules() {
    let repository = repository();
    repository
        .file(
            "styles.css",
            indoc! {r#"
                /* Base theme. */
                .card {
                  /*
                   * Padding around the card.
                   */
                  padding: 1rem; /* inline comment */
                  content: "/* not a comment */";
                }
            "#},
        )
        .commit("add styles.css");

    assert_eq!(
        repository.dry_run().text_after("Lines changed: "),
        "+4 / -0 prod | +0 / -0 tests | +0 / -0 docs | +4 / -0 comments | +0 / -0 blank"
    );
}

#[test]
fn separates_scss_single_and_block_comments_from_rules() {
    let repository = repository();
    repository
        .file(
            "Modal.scss",
            indoc! {r#"
                @use "../css/variables.module" as *;

                // Dialog animation tokens.
                $duration: 180ms;

                /* Spring entrance. */
                .modal {
                  // Keep motion smooth.
                  transition: transform $duration ease-out; // inline
                }
            "#},
        )
        .commit("add Modal.scss");

    let output = repository.dry_run();
    assert_eq!(
        output.text_after("Lines changed: "),
        "+5 / -0 prod | +0 / -0 tests | +0 / -0 docs | +3 / -0 comments | +2 / -0 blank"
    );
    assert!(
        !output.stdout.contains("syntax error"),
        "modern SCSS @use syntax should parse without notices:\n{output}"
    );
}

#[test]
fn classifies_comments_separately_in_test_html_and_css_fixtures() {
    let repository = repository();
    files!(repository, {
        "e2e/fixture.html" => r"
            <!-- Test fixture. -->
            <div>ok</div>
        ",
        "tests/theme.css" => r"
            /* Test stylesheet. */
            body { color: red; }
        ",
    })
    .commit("add test fixtures");

    assert_eq!(
        repository.dry_run().text_after("Lines changed: "),
        "+0 / -0 prod | +2 / -0 tests | +0 / -0 docs | +2 / -0 comments | +0 / -0 blank"
    );
}
