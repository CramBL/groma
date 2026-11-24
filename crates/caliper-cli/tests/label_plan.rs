use caliper_test_util::TestRepository;

fn repository_touching_alpha(config: &str) -> TestRepository {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_caliper"));
    repository
        .file(".caliper.toml", config)
        .file("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n")
        .file("crates/alpha/Cargo.toml", "[package]\nname = \"alpha\"\n")
        .file("crates/alpha/src/lib.rs", "pub fn alpha() {}\n")
        .commit("base")
        .checkout_new_branch("feature")
        .file(
            "crates/alpha/src/lib.rs",
            "pub fn alpha() {}\npub fn beta() {}\n",
        )
        .commit("add beta");
    repository
}

#[test]
fn removes_stale_managed_labels_and_leaves_manual_labels_untouched() {
    let repository = repository_touching_alpha("schema_version = 1\n");

    insta::assert_snapshot!(
        repository
            .caliper([
                "dry-run",
                "--format",
                "json",
                "--existing-label",
                "crate:alpha",
                "--existing-label",
                "crate:removed-crate",
                "--existing-label",
                "size/L",
                "--existing-label",
                "bug",
            ])
            .json_pretty("/publish_decision/plan/labels")
    );
}

#[test]
fn adds_missing_labels_without_creating_them_when_creation_is_disabled() {
    let repository = repository_touching_alpha(
        "schema_version = 1\n\n[publish]\ncreate_missing_labels = false\n",
    );

    insta::assert_snapshot!(
        repository
            .caliper(["dry-run", "--format", "json"])
            .json_pretty("/publish_decision/plan/labels")
    );
}
