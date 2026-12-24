use groma_test_util::{DEFAULT_CONFIG, TestRepository, config, files};
use indoc::indoc;

#[test]
fn classifies_each_rust_test_construct_and_survives_syntax_errors() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(".groma.toml", DEFAULT_CONFIG)
        .file(
            "Cargo.toml",
            indoc! {r#"
                [package]
                name = "widget"
                "#},
        )
        .file("src/lib.rs", "pub fn widget() {}\n")
        .commit("base")
        .checkout_new_branch("feature");
    files!(repository, {
        "src/cfg_all_test.rs" => r#"
            pub fn production() {}

            #[cfg(all(test, feature = "std"))]
            mod std_tests {
                #[test]
                fn works() {}
            }
            "#,
        "src/cfg_any_test.rs" => r#"
            #[cfg(any(test, feature = "testing"))]
            pub fn test_helper() {}
            "#,
        "src/cfg_not_test.rs" => r"
            #[cfg(not(test))]
            pub fn production_only() {}
            ",
        "src/stacked_attributes.rs" => r"
            #[inline]
            #[test]
            fn stacked_attributes() {}
            ",
        "src/configured_test_attribute.rs" => r#"
            #[tokio::test(flavor = "multi_thread")]
            async fn async_test() {}
            "#,
        "src/inner_cfg_test.rs" => r"
            #![cfg(test)]

            fn helper() {}
            ",
        "src/doc_comments.rs" => r"
            //! Module docs
            //! continued

            /// Item docs
            pub fn documented() {}
            ",
        "src/broken_syntax.rs" => r"
            pub fn ok() {}
            pub fn broken( {
                let value = 1;
            }
            ",
    })
    .commit("add one file per construct");

    insta::assert_snapshot!(repository.dry_run_json().report_files());
}

#[test]
fn matches_qualified_test_attributes_by_their_final_segment() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository.file(".groma.toml", DEFAULT_CONFIG);
    files!(repository, {
        "Cargo.toml" => r#"
            [package]
            name = "widget"
            "#,
        "src/lib.rs" => r"
            pub fn prod() -> u32 {
                1
            }
            ",
    })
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

    insta::assert_snapshot!(repository.dry_run_json().report_files());
}

#[test]
fn matches_multi_segment_test_attributes_only_by_their_full_path() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository.file(
        ".groma.toml",
        config!(
            r#"
                [rust]
                test_attributes = ["my::test"]
                "#
        ),
    );
    files!(repository, {
        "Cargo.toml" => r#"
            [package]
            name = "widget"
            "#,
        "src/lib.rs" => r"
            pub fn prod() -> u32 {
                1
            }
            ",
    })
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

    insta::assert_snapshot!(repository.dry_run_json().report_files());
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
        .file(".groma.toml", DEFAULT_CONFIG)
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
        .dry_run_json()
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
        .file(".groma.toml", DEFAULT_CONFIG)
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
            .dry_run_json()
            .json_pretty("/report/files/0/content")
    );
}
