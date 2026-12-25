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
fn separates_cpp_code_doxygen_docs_and_plain_comments() {
    let repository = repository();
    repository
        .file(
            "sdk/cpp/include/demo.hpp",
            indoc! {r#"
                namespace demo {
                /**
                 * @brief Wraps a value.
                 */
                struct Box {
                    /// Stored value.
                    int value;
                    // Internal note.
                    static constexpr const char *RAW = R"(
                // not a comment inside raw string
                /* still not a comment */
                )";
                };
                } // namespace demo
            "#},
        )
        .commit("add C++ header");

    let output = repository.dry_run();
    assert_eq!(
        output.text_after("Lines changed: "),
        "+9 / -0 prod | +0 / -0 tests | +4 / -0 docs | +1 / -0 comments | +0 / -0 blank"
    );
    assert!(
        !output.stdout.contains("syntax error"),
        "C++ header should parse without notices:\n{output}"
    );
}

#[test]
fn classifies_cpp_test_files_with_docs_and_comments_separately() {
    let repository = repository();
    files!(repository, {
        "tests/test_box.cpp" => r"
            /// Checks Box construction.
            // Helper comment.
            int main() {
                return 0;
            }
        ",
    })
    .commit("add C++ test");

    assert_eq!(
        repository.dry_run().text_after("Lines changed: "),
        "+0 / -0 prod | +3 / -0 tests | +1 / -0 docs | +1 / -0 comments | +0 / -0 blank"
    );
}
