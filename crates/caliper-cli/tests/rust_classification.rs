use caliper_test_util::TestRepository;

#[test]
fn classifies_each_rust_test_construct_and_survives_syntax_errors() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_caliper"));
    repository
        .file(".caliper.toml", "schema_version = 1\n")
        .file("Cargo.toml", "[package]\nname = \"widget\"\n")
        .file("src/lib.rs", "pub fn widget() {}\n")
        .commit("base")
        .checkout_new_branch("feature")
        .file(
            "src/cfg_all_test.rs",
            "pub fn production() {}\n\n#[cfg(all(test, feature = \"std\"))]\nmod std_tests {\n    #[test]\n    fn works() {}\n}\n",
        )
        .file(
            "src/cfg_any_test.rs",
            "#[cfg(any(test, feature = \"testing\"))]\npub fn test_helper() {}\n",
        )
        .file(
            "src/cfg_not_test.rs",
            "#[cfg(not(test))]\npub fn production_only() {}\n",
        )
        .file(
            "src/stacked_attributes.rs",
            "#[inline]\n#[test]\nfn stacked_attributes() {}\n",
        )
        .file(
            "src/configured_test_attribute.rs",
            "#[tokio::test(flavor = \"multi_thread\")]\nasync fn async_test() {}\n",
        )
        .file("src/inner_cfg_test.rs", "#![cfg(test)]\n\nfn helper() {}\n")
        .file(
            "src/doc_comments.rs",
            "//! Module docs\n//! continued\n\n/// Item docs\npub fn documented() {}\n",
        )
        .file(
            "src/broken_syntax.rs",
            "pub fn ok() {}\npub fn broken( {\n    let value = 1;\n}\n",
        )
        .commit("add one file per construct");

    insta::assert_snapshot!(
        repository
            .caliper(["dry-run", "--format", "json"])
            .json_pretty("/report/files")
    );
}
