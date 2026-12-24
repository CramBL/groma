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

#[test]
fn matches_qualified_test_attributes_by_their_final_segment() {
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
        .file(
            "src/lib.rs",
            indoc! {r"
                pub fn prod() -> u32 {
                    1
                }
            "},
        )
        .commit("base")
        .checkout_new_branch("feature")
        .file(
            "src/qualified.rs",
            indoc! {r"
                #[rstest::rstest]
                fn qualified_test() {
                    let x = prod();
                    assert_eq!(x, 1);
                }

                #[rstest]
                fn plain_test() {
                    let y = prod();
                    assert_eq!(y, 1);
                }

                #[test_case::test_case]
                fn test_case_qualified() {}

                #[wasm_bindgen_test]
                fn wasm_test() {}

                #[serial_test::serial]
                fn serial_test() {}

                #[test_log::test]
                fn log_test() {}

                #[derive(Debug)]
                struct NotATest;
            "},
        )
        .commit("add qualified attributes");

    insta::assert_snapshot!(
        repository
            .groma(["dry-run", "--format", "json"])
            .json_pretty("/report/files")
    );
}

#[test]
fn matches_multi_segment_test_attributes_only_by_their_full_path() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(
            ".groma.toml",
            indoc! {r#"
                schema_version = 1

                [rust]
                test_attributes = ["my::test"]
            "#},
        )
        .file(
            "Cargo.toml",
            indoc! {r#"
                [package]
                name = "widget"
            "#},
        )
        .file(
            "src/lib.rs",
            indoc! {r"
                pub fn prod() -> u32 {
                    1
                }
            "},
        )
        .commit("base")
        .checkout_new_branch("feature")
        .file(
            "src/qualified.rs",
            indoc! {r"
                #[my::test]
                fn exact() {}

                #[deep::my::test]
                fn not_exact() {}

                #[other::test]
                fn other() {}
            "},
        )
        .commit("add qualified attributes");

    insta::assert_snapshot!(
        repository
            .groma(["dry-run", "--format", "json"])
            .json_pretty("/report/files")
    );
}

const BROKEN_SOURCE: &str = indoc! {r"
    pub fn broken() -> u32 {
        let width = ;
        width
    }

    pub fn first() -> u32 {
        1
    }

    pub fn second() -> u32 {
        2
    }

    pub fn third() -> u32 {
        3
    }
"};

fn parse_notices_after_replacing(from: &str, to: &str) -> String {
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
        .file("src/lib.rs", BROKEN_SOURCE)
        .commit("base")
        .checkout_new_branch("feature")
        .file("src/lib.rs", BROKEN_SOURCE.replace(from, to))
        .commit("change");
    repository
        .groma(["dry-run", "--format", "json"])
        .json_pretty("/report/files/0/content/parse_notices")
}

#[test]
fn ignores_syntax_errors_far_from_the_changed_lines() {
    assert_eq!(parse_notices_after_replacing("    3\n", "    4\n"), "[]");
}

#[test]
fn reports_syntax_errors_near_the_changed_lines() {
    insta::assert_snapshot!(parse_notices_after_replacing(
        "    width\n",
        "    width + 1\n"
    ));
}

#[test]
fn classifies_attributes_on_fields_arms_and_elements() {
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
            "src/nested_attributes.rs",
            indoc! {r"
                pub struct Settings {
                    pub width: u32,
                    #[cfg(test)]
                    pub probe: u32,
                }

                pub fn area(settings: Settings, kind: u8) -> (u32, u32) {
                    let Settings {
                        width,
                        #[cfg(test)]
                        probe: _,
                    } = settings;
                    match kind {
                        #[cfg(test)]
                        0 => (0, 0),
                        _ => (
                            #[expect(clippy::identity_op)]
                            width * 1,
                            width,
                        ),
                    }
                }
                "},
        )
        .commit("add nested attributes");

    insta::assert_snapshot!(
        repository
            .groma(["dry-run", "--format", "json"])
            .json_pretty("/report/files/0/content")
    );
}
