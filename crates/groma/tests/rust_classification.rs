use groma_test_util::TestRepository;
use indoc::indoc;

#[test]
fn classifies_each_rust_test_construct_and_survives_syntax_errors() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(".groma.toml", "schema_version = 1\n")
        .file(
            "Cargo.toml",
            indoc! {r#"
                [package]
                name = "widget"
                "#},
        )
        .file("src/lib.rs", "pub fn widget() {}\n")
        .commit("base")
        .checkout_new_branch("feature")
        .file(
            "src/cfg_all_test.rs",
            indoc! {r#"
                pub fn production() {}

                #[cfg(all(test, feature = "std"))]
                mod std_tests {
                    #[test]
                    fn works() {}
                }
                "#},
        )
        .file(
            "src/cfg_any_test.rs",
            indoc! {r#"
                #[cfg(any(test, feature = "testing"))]
                pub fn test_helper() {}
                "#},
        )
        .file(
            "src/cfg_not_test.rs",
            indoc! {r"
                #[cfg(not(test))]
                pub fn production_only() {}
                "},
        )
        .file(
            "src/stacked_attributes.rs",
            indoc! {r"
                #[inline]
                #[test]
                fn stacked_attributes() {}
                "},
        )
        .file(
            "src/configured_test_attribute.rs",
            indoc! {r#"
                #[tokio::test(flavor = "multi_thread")]
                async fn async_test() {}
                "#},
        )
        .file(
            "src/inner_cfg_test.rs",
            indoc! {r"
                #![cfg(test)]

                fn helper() {}
                "},
        )
        .file(
            "src/doc_comments.rs",
            indoc! {r"
                //! Module docs
                //! continued

                /// Item docs
                pub fn documented() {}
                "},
        )
        .file(
            "src/broken_syntax.rs",
            indoc! {r"
                pub fn ok() {}
                pub fn broken( {
                    let value = 1;
                }
                "},
        )
        .commit("add one file per construct");

    insta::assert_snapshot!(
        repository
            .groma(["dry-run", "--format", "json"])
            .json_pretty("/report/files")
    );
}
