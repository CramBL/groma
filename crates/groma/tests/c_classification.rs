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
fn separates_c_code_doxygen_docs_and_plain_comments() {
    let repository = repository();
    repository
        .file(
            "sdk/c/demo.h",
            indoc! {r#"
                /**
                 * @brief Adds two integers.
                 */
                int add(int a, int b);

                /// Subtracts b from a.
                int sub(int a, int b);

                /*! Multiplies two integers. */
                int mul(int a, int b);

                /**** Decorative banner stays plain comment ****/
                //// Also a plain comment banner.
                // Plain implementation note.
                static const char *URL = "https://example.com /* not a comment */";
            "#},
        )
        .commit("add C header");

    let output = repository.dry_run();
    assert_eq!(
        output.text_after("Lines changed: "),
        "+4 / -0 prod | +0 / -0 tests | +5 / -0 docs | +3 / -0 comments | +3 / -0 blank"
    );
    assert!(
        !output.stdout.contains("syntax error"),
        "C header should parse without notices:\n{output}"
    );
}

#[test]
fn classifies_c_test_files_with_docs_and_comments_separately() {
    let repository = repository();
    files!(repository, {
        "tests/test_add.c" => r"
            /// Verifies add().
            // Setup helper.
            int main(void) {
                return 0;
            }
        ",
    })
    .commit("add C test");

    assert_eq!(
        repository.dry_run().text_after("Lines changed: "),
        "+0 / -0 prod | +3 / -0 tests | +1 / -0 docs | +1 / -0 comments | +0 / -0 blank"
    );
}
