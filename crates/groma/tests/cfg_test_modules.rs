use groma_test_util::TestRepository;
use indoc::indoc;

const HELPER: &str = indoc! {r"
    use super::widget;

    fn helper() -> u32 {
        widget()
    }
"};

fn repository_with_declarations(lib_rs: &str) -> TestRepository {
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
        .file("src/lib.rs", lib_rs)
        .commit("base")
        .checkout_new_branch("feature");
    repository
}

#[test]
fn counts_files_declared_as_cfg_test_modules_as_test() {
    let repository = repository_with_declarations(indoc! {r#"
        pub fn widget() -> u32 {
            1
        }

        #[cfg(test)]
        mod array_test;

        mod plain;

        #[cfg(all(test, feature = "std"))]
        mod gated_all;

        #[cfg(not(test))]
        mod gated_not;

        mod specs {
            #[cfg(test)]
            mod inner;
        }

        mod deep {
            mod deeper {
                #[cfg(test)]
                mod leaf;
            }
        }
    "#});
    repository
        .file("src/array_test.rs", HELPER)
        .file("src/plain.rs", HELPER)
        .file("src/gated_all.rs", HELPER)
        .file("src/gated_not.rs", HELPER)
        .file("src/specs/inner.rs", HELPER)
        .file("src/deep/deeper/leaf.rs", HELPER)
        .commit("add one file per declaration");

    insta::assert_snapshot!(repository.groma(["dry-run", "--format", "json"]));
}

#[test]
fn classifies_each_side_by_its_own_module_declaration() {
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
                pub fn widget() -> u32 {
                    1
                }

                mod helper;
            "},
        )
        .file(
            "src/helper.rs",
            indoc! {r"
                pub fn helper() -> u32 {
                    1
                }
            "},
        )
        .commit("base")
        .checkout_new_branch("feature")
        .file(
            "src/lib.rs",
            indoc! {r"
                pub fn widget() -> u32 {
                    1
                }

                #[cfg(test)]
                mod helper;
            "},
        )
        .file(
            "src/helper.rs",
            indoc! {r"
                pub fn helper() -> u32 {
                    2
                }

                pub fn helper_two() -> u32 {
                    3
                }
            "},
        )
        .commit("gate helper behind cfg(test)");

    insta::assert_snapshot!(
        repository
            .groma(["dry-run", "--format", "json"])
            .json_pretty("/report/files")
    );
}

#[test]
fn counts_deleted_lines_of_a_gated_module_as_test() {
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
                pub fn widget() -> u32 {
                    1
                }

                #[cfg(test)]
                mod array_test;
            "},
        )
        .file("src/array_test.rs", HELPER)
        .commit("base")
        .checkout_new_branch("feature")
        .delete("src/array_test.rs")
        .commit("remove gated module");

    insta::assert_snapshot!(
        repository
            .groma(["dry-run", "--format", "json"])
            .json_pretty("/report/files")
    );
}

#[test]
fn stops_the_lookup_at_the_crate_root() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(".groma.toml", "schema_version = 1\n")
        .file(
            "Cargo.toml",
            indoc! {r#"
                [workspace]
                members = ["crates/*"]
            "#},
        )
        .file(
            "crates/alpha/Cargo.toml",
            indoc! {r#"
                [package]
                name = "alpha"
            "#},
        )
        .file(
            "crates/alpha/src/lib.rs",
            indoc! {r"
                #[cfg(test)]
                mod shared;
            "},
        )
        .file(
            "crates/beta/Cargo.toml",
            indoc! {r#"
                [package]
                name = "beta"
            "#},
        )
        .file(
            "crates/beta/src/lib.rs",
            indoc! {r"
                mod shared;
            "},
        )
        .commit("base")
        .checkout_new_branch("feature")
        .file("crates/beta/src/shared.rs", "pub fn shared() {}\n")
        .commit("add shared module to beta");

    insta::assert_snapshot!(
        repository
            .groma(["dry-run", "--format", "json"])
            .json_pretty("/report/files")
    );
}
