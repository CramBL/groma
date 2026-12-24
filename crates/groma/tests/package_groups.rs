use groma_test_util::TestRepository;
use indoc::{formatdoc, indoc};

const CRATES: [&str; 3] = ["alpha", "beta", "gamma"];

/// A configuration with the label rules off, so only the area labels are left to assert on.
fn config(groups: &str) -> String {
    formatdoc! {r"
        schema_version = 1

        {groups}

        [rules.size]
        enabled = false

        [rules.composition]
        enabled = false

        [rules.missing_tests]
        enabled = false
    "}
}

/// A Cargo workspace of three crates, each with a file to change.
fn repository(config: &str) -> TestRepository {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository.file(".groma.toml", config).file(
        "Cargo.toml",
        indoc! {r#"
            [workspace]
            members = ["crates/*"]
        "#},
    );
    for name in CRATES {
        repository
            .file(
                &format!("crates/{name}/Cargo.toml"),
                formatdoc! {r#"
                    [package]
                    name = "{name}"
                "#},
            )
            .file(&format!("crates/{name}/src/lib.rs"), "pub fn value() {}\n");
    }
    repository.commit("base").checkout_new_branch("feature");
    repository
}

/// The labels groma wants for a change that only adds a function to `path`.
fn labels_after_adding(repository: &TestRepository, path: &str) -> Vec<String> {
    repository
        .file(
            path,
            indoc! {r"
                pub fn value() {}
                pub fn added() {}
            "},
        )
        .commit("add a function");
    repository
        .groma(["dry-run", "--format", "json", "--base", "HEAD~1"])
        .desired_labels()
}

fn rendered_comment(repository: &TestRepository) -> String {
    repository
        .groma(["dry-run", "--format", "json"])
        .json_string("/publish_decision/plan/comment/body")
}

const CORE_GROUP: &str = indoc! {r#"
    [[workspace.groups]]
    label = "area:core"
    members = ["alpha", "beta"]
"#};

#[test]
fn labels_a_group_instead_of_its_crates() {
    let repository = repository(&config(CORE_GROUP));

    assert_eq!(
        labels_after_adding(&repository, "crates/alpha/src/lib.rs"),
        ["area:core"]
    );
    assert_eq!(
        labels_after_adding(&repository, "crates/gamma/src/lib.rs"),
        ["crate:gamma"]
    );
}

#[test]
fn adds_every_group_a_package_belongs_to() {
    let repository = repository(&config(indoc! {r#"
        [[workspace.groups]]
        label = "area:core"
        members = ["alpha", "beta"]

        [[workspace.groups]]
        label = "area:shared"
        members = ["alpha"]
    "#}));

    assert_eq!(
        labels_after_adding(&repository, "crates/alpha/src/lib.rs"),
        ["area:core", "area:shared"]
    );
}

#[test]
fn ignores_a_member_that_no_package_matches() {
    let repository = repository(&config(indoc! {r#"
        [[workspace.groups]]
        label = "area:core"
        members = ["alpha", "not-a-crate"]
    "#}));

    assert_eq!(
        labels_after_adding(&repository, "crates/gamma/src/lib.rs"),
        ["crate:gamma"]
    );
}

#[test]
fn collapses_the_members_of_a_group_into_one_row() {
    let repository = repository(&config(CORE_GROUP));
    repository
        .file(
            "crates/alpha/src/lib.rs",
            indoc! {r"
                pub fn value() {}
                pub fn alpha() {}
            "},
        )
        .file(
            "crates/beta/src/lib.rs",
            indoc! {r"
                pub fn value() {}
                pub fn beta() {}
            "},
        )
        .commit("change two grouped crates");

    let comment = rendered_comment(&repository);

    assert!(
        !comment.contains("crate:alpha") && !comment.contains("crate:beta"),
        "a grouped crate kept its own row:\n{comment}"
    );
    insta::assert_snapshot!(comment);
}

#[test]
fn names_the_group_rows_that_did_not_fit() {
    let repository = repository(indoc! {r#"
        schema_version = 1

        [[workspace.groups]]
        label = "area:core"
        members = ["alpha"]

        [[workspace.groups]]
        label = "area:forge"
        members = ["beta"]

        [publish]
        max_table_rows = 1

        [rules.size]
        enabled = false

        [rules.composition]
        enabled = false

        [rules.missing_tests]
        enabled = false
    "#});
    repository
        .file(
            "crates/alpha/src/lib.rs",
            indoc! {r"
                pub fn value() {}
                pub fn alpha() {}
            "},
        )
        .file(
            "crates/beta/src/lib.rs",
            indoc! {r"
                pub fn value() {}
                pub fn beta() {}
            "},
        )
        .file(
            "crates/gamma/src/lib.rs",
            indoc! {r"
                pub fn value() {}
                pub fn gamma() {}
            "},
        )
        .file("docs/guide.md", "# Guide\n")
        .commit("change two groups, a crate and a file");

    insta::assert_snapshot!(rendered_comment(&repository));
}

#[test]
fn reports_group_labels_as_the_areas_touched() {
    let repository = repository(&config(CORE_GROUP));
    repository
        .file(
            "crates/alpha/src/lib.rs",
            indoc! {r"
                pub fn value() {}
                pub fn alpha() {}
            "},
        )
        .commit("change a grouped crate");

    let output = repository.groma(["dry-run", "--color", "never", "--base", "HEAD~1"]);

    assert!(
        output.stdout.contains("Areas touched: area:core"),
        "{output}"
    );
}

#[test]
fn labels_python_projects_by_group() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository
        .file(
            ".groma.toml",
            config(indoc! {r#"
                [[python.groups]]
                label = "area:python"
                members = ["shapes"]
            "#}),
        )
        .file(
            "packages/shapes/pyproject.toml",
            indoc! {r#"
                [project]
                name = "shapes"
            "#},
        )
        .file("packages/shapes/square.py", "value = 1\n")
        .commit("base")
        .checkout_new_branch("feature")
        .file(
            "packages/shapes/square.py",
            indoc! {r"
                value = 1
                side = 2
            "},
        )
        .commit("change the project");

    assert_eq!(
        repository
            .groma(["dry-run", "--format", "json", "--base", "HEAD~1"])
            .desired_labels(),
        ["area:python"]
    );
}

#[test]
fn removes_a_group_label_no_member_needs_anymore() {
    let repository = repository(&config(CORE_GROUP));
    repository
        .file(
            "crates/gamma/src/lib.rs",
            indoc! {r"
                pub fn value() {}
                pub fn gamma() {}
            "},
        )
        .commit("change a crate outside the group");

    insta::assert_snapshot!(
        repository
            .groma([
                "dry-run",
                "--format",
                "json",
                "--existing-label",
                "area:core",
                "--existing-label",
                "crate:alpha",
            ])
            .json_pretty("/publish_decision/plan/labels")
    );
}

#[test]
fn creates_a_group_label_with_its_configured_color_and_description() {
    let repository = repository(&config(indoc! {r#"
        [[workspace.groups]]
        label = "area:core"
        members = ["alpha"]
        color = "5319e7"
        description = "Touches the core crates"
    "#}));
    repository
        .file(
            "crates/alpha/src/lib.rs",
            indoc! {r"
                pub fn value() {}
                pub fn alpha() {}
            "},
        )
        .commit("change a grouped crate");

    insta::assert_snapshot!(
        repository
            .groma(["dry-run", "--format", "json", "--base", "HEAD~1"])
            .json_pretty("/publish_decision/plan/labels/to_create")
    );
}

#[test]
fn rejects_two_groups_with_one_label() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository.file(
        ".groma.toml",
        indoc! {r#"
            schema_version = 1

            [[workspace.groups]]
            label = "area:core"
            members = ["alpha"]

            [[python.groups]]
            label = "area:core"
            members = ["shapes"]
        "#},
    );

    insta::assert_snapshot!(repository.groma(["validate-config"]));
}

#[test]
fn rejects_a_group_without_named_members() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository.file(
        ".groma.toml",
        indoc! {r#"
            schema_version = 1

            [[workspace.groups]]
            label = "area:core"
            members = []
        "#},
    );

    insta::assert_snapshot!(repository.groma(["validate-config"]));
}

#[test]
fn rejects_a_group_label_a_rule_manages() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository.file(
        ".groma.toml",
        indoc! {r#"
            schema_version = 1

            [[workspace.groups]]
            label = "needs-tests"
            members = ["alpha"]
        "#},
    );

    insta::assert_snapshot!(repository.groma(["validate-config"]));
}

#[test]
fn rejects_groups_while_package_discovery_is_off() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository.file(
        ".groma.toml",
        indoc! {r#"
            schema_version = 1

            [workspace]
            auto_discover_cargo = false

            [[workspace.groups]]
            label = "area:core"
            members = ["alpha"]
        "#},
    );

    insta::assert_snapshot!(repository.groma(["validate-config"]));
}
